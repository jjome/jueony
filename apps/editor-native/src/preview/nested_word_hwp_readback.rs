use jueony_editor_native::{DocumentPage, NestedCellAddress, PageRect};

/// HWP can remove the four-DIP trailing gap after a nested text edit when
/// reparsing stored line layout. Permit only that translation below the owner.
pub(super) fn matches(before: &DocumentPage, after: &DocumentPage, address: &NestedCellAddress) -> bool {
    let Some(owner) = address.path.first() else { return false };
    let Some(bottom) = before.table_cells.iter()
        .filter(|cell| cell.table.anchor == address.anchor && cell.table.control == owner.control)
        .map(|cell| cell.bounds.y + cell.bounds.height).reduce(f64::max)
    else {
        return false;
    };
    fn restore_y(before: PageRect, after: &mut PageRect, bottom: f64) -> bool {
        if before.y >= bottom && ((before.y - after.y) - 4.0).abs() < 1e-9 {
            after.y = before.y;
            true
        } else {
            false
        }
    }
    let mut normalized = after.clone();
    for (left, right) in before.text.iter().zip(&mut normalized.text) {
        if restore_y(left.bounds, &mut right.bounds, bottom)
            && ((left.baseline_y - right.baseline_y) - 4.0).abs() < 1e-9
        {
            right.baseline_y = left.baseline_y;
        }
    }
    for (left, right) in before.tables.iter().zip(&mut normalized.tables) {
        restore_y(*left, right, bottom);
    }
    for (left, right) in before.table_cells.iter().zip(&mut normalized.table_cells) {
        restore_y(left.bounds, &mut right.bounds, bottom);
    }
    before == &normalized
}
