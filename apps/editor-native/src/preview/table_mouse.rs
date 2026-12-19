//! Tables and the mouse: dragging cell borders, and 표 그리기 and 표 지우개.

use std::cell::RefCell;
use std::rc::Rc;

use jueony_editor_native::PageRect;
use jueony_editor_native::table_ops::{CellStart, PageTableCell, TableOp, TableResize};

use super::drawn_text_box::drag_rect;
use super::*;

/// One page DIP (1/96 inch) in HWPUNIT.
const UNITS: f64 = 75.0;
/// How near the pointer takes a column or a row line, in page DIPs.
const COLUMN_REACH: f64 = 3.0;
const ROW_REACH: f64 = 2.0;
/// How near 표 그리기 and 표 지우개 take a table or a line.
const TOOL_REACH: f64 = 6.0;

/// A cell border under the pointer.
#[derive(Clone, Debug)]
pub(crate) struct TableEdge {
    path: CellTablePath,
    cell: CellStart,
    /// 0 left, 1 right, 2 top, 3 bottom.
    side: u8,
    /// The table's part on the page.
    table: PageRect,
}

impl TableEdge {
    pub(crate) fn upright(&self) -> bool {
        self.side < 2
    }

    /// The guide line with the pointer at `(x, y)`.
    pub(crate) fn guide(&self, (x, y): (f64, f64)) -> PageRect {
        if self.upright() { PageRect { x, width: 0.0, ..self.table } } else { PageRect { y, height: 0.0, ..self.table } }
    }
}

/// The table cells last read from a page: the document's identity, its version and the page.
type PageCells = (usize, DocumentVersion, u32, Rc<Vec<PageTableCell>>);

thread_local! {
    /// Kept for the pointer moving over the page.
    static PAGE_CELLS: RefCell<Option<PageCells>> = const { RefCell::new(None) };
}

fn inside(bounds: &PageRect, x: f64, y: f64, reach: f64) -> bool {
    x >= bounds.x - reach && x <= bounds.x + bounds.width + reach && y >= bounds.y - reach && y <= bounds.y + bounds.height + reach
}

/// How much of the stretch `from..to` a drag between `a` and `b` covers, from 0 to 1.
fn covered(from: f64, to: f64, a: f64, b: f64) -> f64 {
    ((to.min(a.max(b)) - from.max(a.min(b))) / (to - from).max(0.01)).clamp(0.0, 1.0)
}

/// The part of a table on the page.
fn table_part(cells: &[PageTableCell], path: &CellTablePath) -> Option<PageRect> {
    let mut own = cells.iter().filter(|cell| cell.table == *path).map(|cell| cell.bounds);
    let first = own.next()?;
    let (left, top, right, bottom) = own.fold((first.x, first.y, first.x + first.width, first.y + first.height), |all, next| {
        (all.0.min(next.x), all.1.min(next.y), all.2.max(next.x + next.width), all.3.max(next.y + next.height))
    });
    Some(PageRect { x: left, y: top, width: right - left, height: bottom - top })
}

/// The innermost table at or just beside a point.
fn table_near(cells: &[PageTableCell], (x, y): (f64, f64)) -> Option<CellTablePath> {
    cells.iter().filter(|cell| inside(&cell.bounds, x, y, TOOL_REACH)).max_by_key(|cell| cell.table.owners().len()).map(|cell| cell.table.clone())
}

impl Preview {
    /// The table cells drawn on the shown page, kept while the page does not change.
    pub(super) fn page_table_cells(&self) -> Option<Rc<Vec<PageTableCell>>> {
        let page = self.page()?;
        if page.table_cells.is_empty() && page.merged_cells.is_empty() && page.tables.is_empty() {
            return None;
        }
        let page = page.index;
        let owner = Arc::as_ptr(&self.editor.review_identity()).cast::<()>() as usize;
        PAGE_CELLS.with_borrow_mut(|kept| {
            if let Some((_, _, _, cells)) = kept.as_ref().filter(|(of, version, index, _)| (*of, *version, *index) == (owner, self.version, page)) {
                return Some(cells.clone());
            }
            let cells = Rc::new(self.editor.cell_view_resolver(self.version).ok()?.page_cells(page));
            *kept = Some((owner, self.version, page, cells.clone()));
            Some(cells)
        })
    }

    /// The border a drag from `(x, y)` would move; that of an inner table before the one around it.
    pub(crate) fn table_edge_at(&self, x: f64, y: f64) -> Option<TableEdge> {
        let cells = self.page_table_cells()?;
        let mut best: Option<(usize, f64, TableEdge)> = None;
        for cell in cells.iter().filter(|cell| inside(&cell.bounds, x, y, COLUMN_REACH)) {
            let (bounds, depth) = (cell.bounds, cell.table.owners().len());
            let (right, bottom) = (bounds.x + bounds.width, bounds.y + bounds.height);
            let (beside, above) = (y >= bounds.y && y <= bottom, x >= bounds.x && x <= right);
            // Lines inside the table are named by the cell before them; left and top borders only
            // count at the table's own edge. Where a cell goes on to another page there is no row
            // line to take.
            let sides = [
                (1, right, beside, COLUMN_REACH), (0, bounds.x, beside && cell.column == 0, COLUMN_REACH),
                (3, bottom, above && !cell.fragment, ROW_REACH), (2, bounds.y, above && !cell.fragment && cell.row == 0, ROW_REACH),
            ];
            for (side, at, level, reach) in sides {
                let away = (if side < 2 { x - at } else { y - at }).abs();
                let nearer = best.as_ref().is_none_or(|(other, nearest, _)| depth > *other || (depth == *other && away < *nearest));
                if level && away <= reach && nearer && let Some(table) = table_part(&cells, &cell.table) {
                    best = Some((depth, away, TableEdge { path: cell.table.clone(), cell: (cell.row, cell.column), side, table }));
                }
            }
        }
        best.map(|(_, _, edge)| edge)
    }

    /// The border `edge` dragged by `(dx, dy)` page DIPs.
    pub(crate) fn drag_table_edge(&mut self, edge: &TableEdge, (dx, dy): (f64, f64), way: TableResize) -> Result<bool, DocumentError> {
        let delta = ((if edge.upright() { dx } else { dy }) * UNITS).round() as i32;
        if delta == 0 {
            return Ok(false);
        }
        self.change_table_by_mouse(&edge.path, &TableOp::Drag { cell: edge.cell, side: edge.side, delta, way })
    }

    /// Runs a command given with the mouse and puts the caret or block back where it was.
    fn change_table_by_mouse(&mut self, path: &CellTablePath, op: &TableOp) -> Result<bool, DocumentError> {
        let before = self.cell_view_location();
        let caret = self.caret;
        let size = |preview: &Self| preview.editor.table_grid(preview.version, path).ok().map(|grid| (grid.rows, grid.columns));
        let grid = size(self);
        let outcome = self.change_table(path, op)?;
        if !outcome.changed {
            return Ok(false);
        }
        match before {
            Some((kept, location)) => {
                // Cells keep their numbers unless the command changed the grid.
                let same = kept != *path || size(self) == grid;
                if !(same && self.set_cell_view(kept, location).is_some()) {
                    self.choose_table_cells(path, false, (outcome.first, outcome.last), (0, 0));
                }
            }
            None => self.apply_edit(Ok(EditReceipt { version: self.version, caret })),
        }
        Ok(true)
    }

    /// What 표 그리기 (or, with `erase`, 표 지우개) shows while the mouse is down: a line in a table,
    /// the new table elsewhere.
    pub(crate) fn table_tool_outline(&self, from: (f64, f64), to: (f64, f64), erase: bool) -> PageRect {
        let whole = drag_rect(from, to);
        let in_table = self.page_table_cells().is_some_and(|cells| table_near(&cells, from).is_some());
        if !erase && (!in_table || self.drawn_diagonal(from, to).is_some()) {
            return whole;
        }
        if whole.width >= whole.height { PageRect { y: from.1, height: 0.0, ..whole } } else { PageRect { x: from.0, width: 0.0, ..whole } }
    }

    /// Whether a point is at or beside a table of the page.
    pub(crate) fn table_tool_reaches(&self, at: (f64, f64)) -> bool {
        self.page_table_cells().is_some_and(|cells| table_near(&cells, at).is_some())
    }

    /// The cell a drag runs across from corner to corner, and whether from its top left.
    fn drawn_diagonal(&self, from: (f64, f64), to: (f64, f64)) -> Option<(CellTablePath, CellStart, bool)> {
        let cells = self.page_table_cells()?;
        let path = table_near(&cells, from)?;
        let cell = cells.iter().find(|cell| {
            cell.table == path && inside(&cell.bounds, from.0, from.1, 0.0) && inside(&cell.bounds, to.0, to.1, 0.0)
        })?;
        ((to.0 - from.0).abs() >= cell.bounds.width * 0.6 && (to.1 - from.1).abs() >= cell.bounds.height * 0.6)
            .then(|| (path, (cell.row, cell.column), (to.0 > from.0) == (to.1 > from.1)))
    }

    /// 표 그리기 let go: a row or column line through the cells the drag crossed, a diagonal in one
    /// cell, or a new table the size of the drag. Returns whether something was drawn.
    pub(crate) fn draw_table(&mut self, from: (f64, f64), to: (f64, f64)) -> Result<bool, DocumentError> {
        let cells = self.page_table_cells().unwrap_or_default();
        let Some(path) = table_near(&cells, from) else { return self.draw_new_table(from, to) };
        if let Some((path, cell, down)) = self.drawn_diagonal(from, to) {
            return self.change_table_by_mouse(&path, &TableOp::DrawDiagonal { cell, down });
        }
        let rows = (to.0 - from.0).abs() >= (to.1 - from.1).abs();
        let crossed: Vec<(CellStart, i32)> = cells.iter().filter(|cell| cell.table == path && !cell.fragment).filter_map(|cell| {
            let bounds = cell.bounds;
            let (offset, side, share) = if rows {
                (from.1 - bounds.y, bounds.height, covered(bounds.x, bounds.x + bounds.width, from.0, to.0))
            } else {
                (from.0 - bounds.x, bounds.width, covered(bounds.y, bounds.y + bounds.height, from.1, to.1))
            };
            (offset > 0.0 && offset < side && share > 0.5).then(|| ((cell.row, cell.column), (offset * UNITS).round() as i32))
        }).collect();
        if crossed.is_empty() {
            return Ok(false);
        }
        self.change_table_by_mouse(&path, &TableOp::DrawLine { rows, cells: crossed })
    }

    fn draw_new_table(&mut self, from: (f64, f64), to: (f64, f64)) -> Result<bool, DocumentError> {
        let rect = drag_rect(from, to);
        // Under 5 mm by 1 mm it is a click, not a table.
        if rect.width < 19.0 || rect.height < 4.0 {
            return Ok(false);
        }
        let at = match self.body_hit(rect.x, rect.y) {
            Some(hit) => hit.paragraph,
            None => self.body_insertion()?.1.paragraph,
        };
        let widest = self.editor.table_column_width_at(self.version, at).map_or(u32::MAX, |width| width.0);
        let units = |dips: f64| (dips.max(0.0) * UNITS).round() as u32;
        let size = (units(rect.width).min(widest), units(rect.height));
        let offset = (units(rect.x) as i32, units(rect.y) as i32);
        let (version, table) = self.editor.insert_drawn_table(self.version, at, offset, size)?;
        self.cancel_pending_input();
        self.apply_edit(Ok(EditReceipt { version, caret: TextPosition { paragraph: table.anchor, byte: 0 } }));
        if let Ok(path) = CellTablePath::new(table, &[]) {
            self.choose_table_cells(&path, false, ((0, 0), (0, 0)), (0, 0));
        }
        Ok(true)
    }

    /// 표 지우개 let go: the borders along the drag go. Returns whether one did.
    pub(crate) fn erase_table_lines(&mut self, from: (f64, f64), to: (f64, f64)) -> Result<bool, DocumentError> {
        let cells = self.page_table_cells().ok_or(DocumentError::Unsupported)?;
        let Some(path) = table_near(&cells, from) else { return Ok(false) };
        let level = (to.0 - from.0).abs() >= (to.1 - from.1).abs();
        let mut edges: Vec<(CellStart, u8)> = Vec::new();
        for cell in cells.iter().filter(|cell| cell.table == path) {
            let bounds = cell.bounds;
            let (near, far, at, share, sides) = if level {
                (bounds.y, bounds.y + bounds.height, from.1, covered(bounds.x, bounds.x + bounds.width, from.0, to.0), (2, 3))
            } else {
                (bounds.x, bounds.x + bounds.width, from.0, covered(bounds.y, bounds.y + bounds.height, from.1, to.1), (0, 1))
            };
            if share >= 0.4 {
                if (far - at).abs() <= TOOL_REACH { edges.push(((cell.row, cell.column), sides.1)); }
                if (near - at).abs() <= TOOL_REACH { edges.push(((cell.row, cell.column), sides.0)); }
            }
        }
        if edges.is_empty() {
            return Ok(false);
        }
        self.change_table_by_mouse(&path, &TableOp::Erase { edges })
    }
}
