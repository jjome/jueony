use jueony_editor_native::{DocumentPage, NestedCellAddress, PageRect};

// The observed HWP readback moves the entire tail up by 300 HWPUNIT.
const TRAILING_SHIFT: f64 = 300.0 * 96.0 / 7200.0;
const EPSILON: f64 = 1e-9;

fn shifted(before: f64, after: f64) -> bool {
    ((before - after) - TRAILING_SHIFT).abs() < EPSILON
}

fn contains(table: &PageRect, cell: &PageRect) -> bool {
    cell.x >= table.x - EPSILON && cell.y >= table.y - EPSILON
        && cell.x + cell.width <= table.x + table.width + EPSILON
        && cell.y + cell.height <= table.y + table.height + EPSILON
}

/// Accept only the observed HWP translation of the flow below the owner.
pub(super) fn matches(before: &DocumentPage, after: &DocumentPage, address: &NestedCellAddress) -> bool {
    let Some(owner) = address.path.first() else { return false };
    let Some(bottom) = before.table_cells.iter()
        .filter(|cell| cell.table.anchor == address.anchor && cell.table.control == owner.control)
        .map(|cell| cell.bounds.y + cell.bounds.height).reduce(f64::max)
    else {
        return false;
    };
    let mut normalized = after.clone();
    let mut moved_text = false;
    for (left, right) in before.text.iter().zip(&mut normalized.text) {
        if left.bounds.y < bottom {
            continue;
        }
        if !shifted(left.bounds.y, right.bounds.y) || !shifted(left.baseline_y, right.baseline_y) {
            return false;
        }
        moved_text = true;
        right.bounds.y = left.bounds.y;
        right.baseline_y = left.baseline_y;
    }
    for (left, right) in before.tables.iter().zip(&mut normalized.tables) {
        if left.y >= bottom {
            if !shifted(left.y, right.y) {
                return false;
            }
            right.y = left.y;
        }
    }
    for (left, right) in before.table_cells.iter().zip(&mut normalized.table_cells) {
        if left.bounds.y >= bottom {
            if !shifted(left.bounds.y, right.bounds.y)
                || !before.tables.iter().any(|table| table.y >= bottom && contains(table, &left.bounds))
            {
                return false;
            }
            right.bounds.y = left.bounds.y;
        }
    }
    moved_text && before == &normalized
}
