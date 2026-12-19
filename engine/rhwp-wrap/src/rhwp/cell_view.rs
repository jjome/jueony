use ::rhwp::renderer::layout::{CellContext, EmbeddedTextMeasurer, TextMeasurer};
use ::rhwp::renderer::render_tree::{RenderNode, RenderNodeType, TextRunNode};

use super::{body_table, fields::read_simple_cell_field, page_rect, parse_body_caret_rect, scalar_json_field, Control, EngineDocument};
use crate::{BodyParagraph, CaretRect, CellInputField, CellParagraph, CellViewPosition, NestedTableOwner, TableAddress, TableCellRegion};

type PathEntry = (usize, usize, usize);

struct NestedFieldSource<'a> {
    field: CellInputField<'a>,
    text: &'a str,
    path: Vec<PathEntry>,
    spans: Vec<(u16, u16)>,
}

impl EngineDocument {
    pub(crate) fn view_page_count(&self) -> u32 {
        self.core.page_count()
    }

    pub(crate) fn view_cell_input_field(
        &self, page: u32, x: f64, y: f64,
    ) -> Option<(CellInputField<'_>, usize)> {
        let (hit, caret) = self.view_cell_hit(page, x, y)?;
        if !hit.owners.is_empty() || caret.page_index != page {
            return None;
        }
        let target = CellParagraph {
            table: hit.root, row: hit.row, column: hit.column, paragraph: hit.paragraph,
        };
        let field = self.cell_input_field_in(target)?;
        let byte = hit.byte.checked_sub(field.bytes.start)?;
        if !field.value.is_char_boundary(byte) {
            return None;
        }
        let table = body_table(&self.core, hit.root)?;
        let (index, cell) = super::unmerged_cell(table, hit.row, hit.column).ok()?;
        let source = &cell.paragraphs.get(hit.paragraph)?.text;
        let start = source.get(..field.bytes.start)?.chars().count();
        let end = start + field.value.chars().count();
        let path = [(hit.root.control, index, hit.paragraph)];
        let tree = self.core.build_page_render_tree(page).ok()?;
        let mut matching = 0;
        let mut cells_at_point = 0;
        visit(&tree.root, &mut |node| {
            if cell_frame_contains(node, x, y) {
                cells_at_point += 1;
            }
            let RenderNodeType::TextRun(run) = &node.node_type else { return };
            let bounds = page_rect(node.bbox);
            let Some(run_start) = run.char_start else { return };
            let Some(run_end) = run_start.checked_add(run.text.chars().count()) else { return };
            let (lo, hi) = (start.max(run_start), end.min(run_end));
            if lo >= hi || !(bounds.y <= y && y < bounds.y + bounds.height) {
                return;
            }
            let edge = |scalar| run_caret(run, bounds, page, hit.root.anchor, &path, source, scalar);
            if let (Some(left), Some(right)) = (edge(lo), edge(hi)) {
                if left.x <= x && x < right.x {
                    matching += 1;
                }
            }
        });
        // Native hit testing chooses a single cell even where floating tables
        // overlap. A saved field selection must not depend on that tie-break.
        (cells_at_point == 1 && matching == 1).then_some((field, byte))
    }

    pub(crate) fn nested_cell_input_field(
        &self, address: crate::CellInputFieldAddress, owners: &[NestedTableOwner],
    ) -> Option<CellInputField<'_>> {
        let field = self.nested_field_source(address.paragraph, owners)?.field;
        (field.address == address).then_some(field)
    }

    pub(crate) fn view_nested_cell_input_field(
        &self, page: u32, x: f64, y: f64,
    ) -> Option<(Vec<NestedTableOwner>, CellInputField<'_>, usize, CaretRect)> {
        let (hit, caret) = self.view_cell_hit(page, x, y)?;
        if caret.page_index != page || hit.owners.is_empty() {
            return None;
        }
        let target = CellParagraph {
            table: hit.root, row: hit.row, column: hit.column, paragraph: hit.paragraph,
        };
        let NestedFieldSource { field, text: source, path, spans } = self.nested_field_source(target, &hit.owners)?;
        let byte = hit.byte.checked_sub(field.bytes.start)?;
        if !field.value.is_char_boundary(byte) {
            return None;
        }

        let tree = self.core.build_page_render_tree(page).ok()?;
        let body = unique_visible_descendant(&tree.root, |node| matches!(node.node_type, RenderNodeType::Body { .. }))?;
        let mut parent = body;
        for (depth, (&(control, index, _), &span)) in path.iter().zip(&spans).enumerate() {
            let table = unique_visible_descendant(parent, |node| {
                let RenderNodeType::Table(table) = &node.node_type else { return false };
                let matches_owner = match &table.cell_context {
                    None => depth == 0 && table.para_index == Some(hit.root.anchor.paragraph),
                    Some(context) => depth != 0
                        && matches_table_path(context, hit.root.anchor.paragraph, &path[..depth], control),
                };
                matches_owner && table.section_index == Some(hit.root.anchor.section)
                    && table.control_index == Some(control)
            })?;
            let mut cells = table.children.iter().filter(|node| {
                node.visible && !node.editor_only && matches!(&node.node_type, RenderNodeType::TableCell(cell)
                    if cell.model_cell_index.and_then(|id| usize::try_from(id).ok()) == Some(index)
                        && (cell.row_span, cell.col_span) == span && !cell.page_fragment)
            });
            parent = cells.next()?;
            if cells.next().is_some() || !cell_frame_contains(parent, x, y) {
                return None;
            }
        }
        let mut frames = 0;
        visit(&tree.root, &mut |node| frames += usize::from(cell_frame_contains(node, x, y)));
        // The exact ancestor chain already contains the click. Any other cell
        // at that position makes the owner ambiguous.
        if frames != path.len() {
            return None;
        }

        let start = source.get(..field.bytes.start)?.chars().count();
        let end = start.checked_add(field.value.chars().count())?;
        let frame = page_rect(parent.bbox);
        let mut intervals = Vec::new();
        visit(parent, &mut |node| {
            let RenderNodeType::TextRun(run) = &node.node_type else { return };
            let Some(run_start) = run.char_start else { return };
            let Some(run_end) = run_start.checked_add(run.text.chars().count()) else { return };
            let (lo, hi) = (start.max(run_start), end.min(run_end));
            if lo >= hi {
                return;
            }
            let bounds = page_rect(node.bbox);
            let edge = |scalar| run_caret(run, bounds, page, hit.root.anchor, &path, source, scalar);
            if let (Some(left), Some(right)) = (edge(lo), edge(hi)) {
                if left.x >= frame.x && left.x < right.x && right.x <= frame.x + frame.width
                    && bounds.y >= frame.y && bounds.y + bounds.height <= frame.y + frame.height
                {
                    let contains = left.x <= x && x < right.x && bounds.y <= y && y < bounds.y + bounds.height;
                    intervals.push((lo, hi, contains));
                }
            }
        });
        intervals.sort_unstable();
        let mut next = start;
        let mut matches = 0;
        for (lo, hi, contains) in intervals {
            if lo != next {
                return None;
            }
            next = hi;
            matches += usize::from(contains);
        }
        (next == end && matches == 1).then_some((hit.owners, field, byte, caret))
    }

    fn nested_field_source(
        &self, target: CellParagraph, owners: &[NestedTableOwner],
    ) -> Option<NestedFieldSource<'_>> {
        if !(1..=8).contains(&owners.len()) {
            return None;
        }
        let mut table = body_table(&self.core, target.table)?;
        let mut control = target.table.control;
        let mut path = Vec::with_capacity(owners.len() + 1);
        let mut spans = Vec::with_capacity(owners.len() + 1);
        let cells = owners.iter().map(|owner| (owner.row, owner.column, owner.paragraph, Some(owner.control)))
            .chain(std::iter::once((target.row, target.column, target.paragraph, None)));
        for (row, col, paragraph, next) in cells {
            if row >= table.row_count || col >= table.col_count {
                return None;
            }
            let index = table.cell_index_at(row, col)?;
            let cell = table.cells.get(index)?;
            let span = (cell.row_span, cell.col_span);
            if (cell.row, cell.col) != (row, col) || cell.row_span == 0 || cell.col_span == 0
                || row.checked_add(cell.row_span).is_none_or(|end| end > table.row_count)
                || col.checked_add(cell.col_span).is_none_or(|end| end > table.col_count)
                || (span != (1, 1) && super::cell_geometry::is_repeating_heading(table, cell))
                || table.common.locked || cell.cell_protect()
            {
                return None;
            }
            path.push((control, index, paragraph));
            spans.push(span);
            let paragraph = cell.paragraphs.get(paragraph)?;
            let Some(next) = next else {
                return Some(NestedFieldSource {
                    field: read_simple_cell_field(target, paragraph)?, text: &paragraph.text, path, spans,
                });
            };
            let Control::Table(nested) = paragraph.controls.get(next)? else { return None };
            control = next;
            table = nested;
        }
        None
    }

    pub(crate) fn view_cell_hit(&self, page: u32, x: f64, y: f64) -> Option<(CellViewPosition, CaretRect)> {
        if page >= self.core.page_count() || !x.is_finite() || !y.is_finite() {
            return None;
        }
        let encoded = self.core.hit_test_native(page, x, y).ok()?;
        let (root, path, scalar, caret) = parse_hit(&encoded)?;
        let mut table = body_table(&self.core, root)?;
        let &(_, index, _) = path.first()?;
        let cell = table.cells.get(index)?;
        if !super::cell_geometry::is_direct_cell_owner_on_page(&self.core, root, table, index, page) {
            return None;
        }
        let needs_complete_frame = if path.len() == 1 {
            cell.row_span > 1 || cell.col_span > 1
        } else {
            super::cell_geometry::is_repeating_heading(table, cell)
        };
        if needs_complete_frame {
            // Native hits can name the same model cell in repeated or cut frames.
            // The complete owner frame must contain the click on this page.
            let matching = self.view_table_regions(page, root, &[]).into_iter().filter(|region| {
                region.row == cell.row && region.column == cell.col
                    && x >= region.bounds.x && x < region.bounds.x + region.bounds.width
                    && y >= region.bounds.y && y < region.bounds.y + region.bounds.height
            }).count();
            if caret.page_index != page || matching != 1 {
                return None;
            }
        }
        let mut owners = Vec::new();
        for (index, &(_, cell, paragraph)) in path.iter().enumerate() {
            let cell = table.cells.get(cell)?;
            let Some(&(control, _, _)) = path.get(index + 1) else {
                let leaf = cell.paragraphs.get(paragraph)?;
                let text = leaf.text.as_str();
                // Each 글자 겹치기 takes one caret position of the core's (12-17, nested cells).
                let scalar = super::char_overlap::text_scalar(leaf, scalar);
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
        if let Some(&(_, index, _)) = path.first() {
            // A nested frame inherits the ownership of its outer body-table cell.
            // Repeated headings retain the same model path when rendered again.
            let Some(outer) = body_table(&self.core, root) else { return Vec::new() };
            if !super::cell_geometry::is_direct_cell_owner_on_page(&self.core, root, outer, index, page) {
                return Vec::new();
            }
        }
        let Ok(tree) = self.core.build_page_render_tree(page) else { return Vec::new() };
        let Some(model) = self.view_table(root, owners) else { return Vec::new() };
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
                if !node.visible || node.editor_only || cell.page_fragment {
                    return None;
                }
                if owners.is_empty() {
                    let index = model.cell_index_at(cell.row, cell.col)?;
                    if !super::cell_geometry::is_direct_cell_owner_on_page(&self.core, root, model, index, page) {
                        return None;
                    }
                }
                Some(TableCellRegion {
                    table: root, row: cell.row, column: cell.col, bounds: page_rect(node.bbox),
                })
            }));
        });
        regions
    }

    pub(crate) fn view_cell_caret(&self, position: &CellViewPosition) -> Option<CaretRect> {
        let cell = self.view_cell(position.root, &position.owners, position.row, position.column)?;
        let paragraph = cell.paragraphs.get(position.paragraph)?;
        let text = paragraph.text.as_str();
        let scalar = text.get(..position.byte)?.chars().count();
        let layout_path = if !position.owners.is_empty() && paragraph.controls.is_empty() {
            let (mut path, control) = self.view_path(position.root, &position.owners)?;
            let index = self.view_table(position.root, &position.owners)?.cells.iter()
                .position(|candidate| std::ptr::eq(candidate, cell))?;
            path.push((control, index, position.paragraph));
            Some(path)
        } else {
            None
        };
        if cell.text_direction != 0 {
            let (mut path, control) = self.view_path(position.root, &position.owners)?;
            let index = self.view_table(position.root, &position.owners)?.cells.iter()
                .position(|candidate| std::ptr::eq(candidate, cell))?;
            path.push((control, index, position.paragraph));
            let anchor = position.root.anchor;
            let (page_index, caret) = self.core.vertical_story_caret_anywhere(anchor.section, anchor.paragraph, &path, scalar)?;
            return Some(CaretRect { page_index, x: caret.x, y: caret.y, height: caret.length, turned: true });
        }
        // Preserve native hit-tested carets where an exact logical boundary can be hit.
        for page in 0..self.core.page_count() {
            let regions = self.view_table_regions(page, position.root, &position.owners);
            let Some(region) = regions.iter().find(|r| (r.row, r.column) == (position.row, position.column)) else { continue };
            let tree = self.core.build_page_render_tree(page).ok()?;
            let mut probe = Vec::new();
            let mut layout_caret = None;
            visit(&tree.root, &mut |node| {
                if let RenderNodeType::TextRun(run) = &node.node_type {
                    let bounds = page_rect(node.bbox);
                    let y = bounds.y + bounds.height / 2.0;
                    if y >= region.bounds.y && y < region.bounds.y + region.bounds.height
                        && bounds.x >= region.bounds.x && bounds.x < region.bounds.x + region.bounds.width {
                        probe.push((bounds.x, (bounds.x + bounds.width).min(region.bounds.x + region.bounds.width - 0.001), y));
                    }
                    if layout_caret.is_none() {
                        if let Some(path) = &layout_path {
                            layout_caret = run_caret(run, bounds, page, position.root.anchor, path, text, scalar);
                        }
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
            if layout_caret.is_some() {
                return layout_caret;
            }
        }
        self.caret_beside_objects(position, cell, paragraph, scalar)
    }

    /// The caret in a nested cell's paragraph that holds objects: where the engine puts it in the
    /// text, or at the edge of the object standing there.
    fn caret_beside_objects(
        &self, position: &CellViewPosition, cell: &::rhwp::model::table::Cell, paragraph: &::rhwp::model::paragraph::Paragraph, scalar: usize,
    ) -> Option<CaretRect> {
        if position.owners.is_empty() || paragraph.controls.is_empty() {
            return None;
        }
        let (mut path, control) = self.view_path(position.root, &position.owners)?;
        let index = self.view_table(position.root, &position.owners)?.cells.iter().position(|candidate| std::ptr::eq(candidate, cell))?;
        path.push((control, index, position.paragraph));
        let anchor = position.root.anchor;
        let in_text = self.core.inner_cursor_rect_native(anchor.section, anchor.paragraph, &path, scalar).ok()
            .and_then(|reply| serde_json::from_str::<serde_json::Value>(&reply).ok())
            .and_then(|reply| Some(CaretRect {
                page_index: u32::try_from(reply["pageIndex"].as_u64()?).ok()?, x: reply["x"].as_f64()?, y: reply["y"].as_f64()?,
                height: reply["height"].as_f64().filter(|height| *height > 0.0)?, turned: reply["turned"].as_bool().unwrap_or(false),
            }));
        if in_text.is_some() {
            return in_text;
        }
        // After the last object standing at the caret, or before the first one past it.
        let places = paragraph.control_text_positions();
        let (object, after) = match places.iter().rposition(|place| *place <= scalar) {
            Some(object) => (object, true),
            None => (0, false),
        };
        (0..self.core.page_count()).find_map(|page_index| {
            let tree = self.core.build_page_render_tree(page_index).ok()?;
            let shown = super::page_objects::listed(&self.core, &tree.root).into_iter().find(|known| {
                known.path.control == object && (known.path.section, known.path.paragraph) == (anchor.section, anchor.paragraph)
                    && super::inner_address::steps_of(&known.path) == path
            })?;
            let x = shown.bounds.x + if after { shown.bounds.width } else { 0.0 };
            Some(CaretRect { page_index, x, y: shown.bounds.y, height: shown.bounds.height.max(1.0), turned: false })
        })
    }

    pub(super) fn view_path(&self, root: TableAddress, owners: &[NestedTableOwner]) -> Option<(Vec<PathEntry>, usize)> {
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

fn run_caret(
    run: &TextRunNode, bounds: crate::Rect, page_index: u32, anchor: BodyParagraph,
    path: &[PathEntry], source: &str, scalar: usize,
) -> Option<CaretRect> {
    let context = run.cell_context.as_ref()?;
    let start = run.char_start?;
    let local = scalar.checked_sub(start)?;
    let count = run.text.chars().count();
    if run.section_index != Some(anchor.section) || context.parent_para_index != anchor.paragraph
        || context.in_textbox || run.is_vertical || run.rotation != 0.0 || run.char_overlap.is_some()
        || count == 0 || local > count || run.display_or_text() != run.text
        || !context.path.iter().map(|step| (step.control_index, step.cell_index, step.cell_para_index)).eq(path.iter().copied())
        || !source.chars().skip(start).take(count).eq(run.text.chars())
    {
        return None;
    }
    // A rendered boundary may have no hit interval, for example at an emoji's trailing edge.
    // Replay the same layout positions used by native hit testing for plain horizontal runs.
    let advance = match &run.layout_positions {
        Some(positions) if positions.len() == count + 1 => positions[local],
        Some(_) => return None,
        None => *EmbeddedTextMeasurer.compute_char_positions(&run.text, &run.style).get(local)?,
    };
    let x = bounds.x + advance;
    (x.is_finite() && bounds.y.is_finite() && bounds.height.is_finite() && bounds.height > 0.0)
        .then_some(CaretRect { page_index, x, y: bounds.y, height: bounds.height, turned: false })
}

fn visit(node: &RenderNode, visit_node: &mut impl FnMut(&RenderNode)) {
    if node.visible && !node.editor_only {
        visit_node(node);
        for child in &node.children {
            visit(child, visit_node);
        }
    }
}

fn cell_frame_contains(node: &RenderNode, x: f64, y: f64) -> bool {
    if !matches!(&node.node_type, RenderNodeType::TableCell(_)) {
        return false;
    }
    let bounds = page_rect(node.bbox);
    bounds.x <= x && x < bounds.x + bounds.width && bounds.y <= y && y < bounds.y + bounds.height
}

fn unique_visible_descendant(node: &RenderNode, predicate: impl Fn(&RenderNode) -> bool) -> Option<&RenderNode> {
    fn find<'a>(node: &'a RenderNode, predicate: &impl Fn(&RenderNode) -> bool, found: &mut Option<&'a RenderNode>) -> bool {
        if !node.visible || node.editor_only {
            return true;
        }
        if predicate(node) && found.replace(node).is_some() {
            return false;
        }
        node.children.iter().all(|child| find(child, predicate, found))
    }
    let mut found = None;
    find(node, &predicate, &mut found).then_some(found).flatten()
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::DocumentFormat;

    #[test]
    fn n016_protected_root_cell_field_has_no_selection_source_after_reopen() {
        let fixture = include_bytes!("../../../../apps/editor-native/tests/fixtures/n016-overlapping-fields.hwpx");
        for table_locked in [false, true] {
            let mut seed = EngineDocument::open(fixture).unwrap();
            let target = seed.core.document().sections[0].paragraphs.iter().enumerate().find_map(|(paragraph, owner)| {
                owner.controls.iter().enumerate().find_map(|(control, value)| {
                    let Control::Table(table) = value else { return None; };
                    let cell = table.cells.first()?;
                    Some(CellParagraph {
                        table: TableAddress { anchor: BodyParagraph { section: 0, paragraph }, control },
                        row: cell.row, column: cell.col, paragraph: 0,
                    })
                })
            }).unwrap();
            let address = seed.cell_input_field_in(target).unwrap().address;
            let control = &mut seed.core.document_mut().sections[0].paragraphs[target.table.anchor.paragraph]
                .controls[target.table.control];
            let Control::Table(table) = control else { unreachable!() };
            if table_locked {
                table.common.locked = true;
            } else {
                table.cells[0].set_cell_protect(true);
            }
            for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
                let bytes = seed.encode(format).unwrap();
                let reopened = EngineDocument::open(&bytes).unwrap();
                let table = body_table(&reopened.core, target.table).unwrap();
                let (_, cell) = super::super::unmerged_cell(table, target.row, target.column).unwrap();
                assert_eq!((table.common.locked, cell.cell_protect()), (table_locked, !table_locked), "{format:?}");
                assert_eq!(super::super::fields::read_simple_cell_field(target, &cell.paragraphs[0]).unwrap().address, address);
                let before = reopened.encode(format).unwrap();
                assert!(reopened.cell_input_field(address).is_none(), "{format:?}: selection source");
                assert_eq!(reopened.encode(format).unwrap(), before);
            }
        }
    }

    #[test]
    fn overlapping_root_table_cells_do_not_offer_a_field_selection() {
        use sha2::{Digest, Sha256};
        let source = include_bytes!("../../../../apps/editor-native/tests/fixtures/n016-overlapping-fields.hwpx");
        let input = EngineDocument::open(source).unwrap();
        for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            let document = EngineDocument::open(&input.encode(format).unwrap()).unwrap();
            let before = document.encode(format).unwrap();
            let page = 0;
            let tree = document.core.build_page_render_tree(page).unwrap();
            let mut points = Vec::new();
            visit(&tree.root, &mut |node| {
                let RenderNodeType::TextRun(run) = &node.node_type else { return };
                if !run.text.contains('가') { return; }
                let bounds = page_rect(node.bbox);
                let y = bounds.y + bounds.height / 2.0;
                for dx in 1..bounds.width.ceil() as u32 {
                    points.push((bounds.x + f64::from(dx), y));
                }
            });
            let mut blocked = false;
            let mut available = false;
            for (x, y) in points {
                let Some((hit, _)) = document.view_cell_hit(page, x, y) else { continue };
                let Some(field) = document.cell_input_field_in(CellParagraph {
                    table: hit.root, row: hit.row, column: hit.column, paragraph: hit.paragraph,
                }) else { continue };
                if !field.bytes.contains(&hit.byte) { continue; }
                let mut frames = 0;
                visit(&tree.root, &mut |node| frames += usize::from(cell_frame_contains(node, x, y)));
                if frames > 1 {
                    blocked = true;
                    assert!(document.view_cell_input_field(page, x, y).is_none());
                } else if document.view_cell_input_field(page, x, y).is_some() {
                    available = true;
                }
            }
            assert!(blocked && available, "{format:?}: overlap and isolated field hits must both occur");
            let after = document.encode(format).unwrap();
            assert_eq!(Sha256::digest(&before), Sha256::digest(&after));
            assert_eq!(after, before);
        }
    }

    #[test]
    fn nested_caret_resolves_utf8_boundaries_in_both_formats() {
        let hwpx = include_bytes!("../../../../apps/editor-native/tests/fixtures/nested-cell-state.hwpx");
        let hwp = EngineDocument::open(hwpx).unwrap().encode(DocumentFormat::Hwp).unwrap();
        for (format, bytes) in [("HWP", hwp.as_slice()), ("HWPX", hwpx.as_slice())] {
            let document = EngineDocument::open(bytes).unwrap();
            let root = (0..8).find_map(|paragraph| {
                document.tables_in_paragraph(BodyParagraph { section: 0, paragraph }).ok()?.into_iter().next()
            }).unwrap();
            let mut position = CellViewPosition {
                root,
                owners: vec![
                    NestedTableOwner { row: 0, column: 1, paragraph: 0, control: 0 },
                    NestedTableOwner { row: 1, column: 0, paragraph: 0, control: 0 },
                ],
                row: 0, column: 0, paragraph: 0, byte: 0,
            };
            let text = "중첩 셀🙂";
            let mut previous: Option<CaretRect> = None;
            for byte in text.char_indices().map(|(byte, _)| byte).chain([text.len()]) {
                position.byte = byte;
                let caret = document.view_cell_caret(&position).unwrap_or_else(|| panic!("{format}: no caret at byte {byte}"));
                println!("{format} byte {byte}: {caret:?}");
                assert!(caret.x.is_finite() && caret.y.is_finite() && caret.height > 0.0);
                if let Some(before) = previous {
                    assert!(
                        caret.page_index > before.page_index
                            || (caret.page_index == before.page_index && (caret.y > before.y + 0.1
                                || ((caret.y - before.y).abs() <= 0.1 && caret.x >= before.x - 0.1))),
                        "{format}: caret moved backward at byte {byte}: {before:?} → {caret:?}",
                    );
                }
                previous = Some(caret);
            }
            for bad in [1, text.len() - 1, text.len() + 1] {
                position.byte = bad;
                assert!(document.view_cell_caret(&position).is_none(), "{format}: invalid byte {bad}");
            }
        }
    }
}
