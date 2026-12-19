use crate::view_preferences::{
    CellCoordinate, CellTablePath, CellViewLocation, CellViewResolver, NestedTableOwner,
    validate_cell_view_location,
};
use crate::field_editing::{CellInputField, CellInputFieldAddress};

use super::{Document, app_caret, app_cell, app_table, engine_table, page_rect, read_direct_cell_endnote};

/// Read-only resolver borrowed from the exact open document revision.
pub struct DocumentCellViewResolver<'a> {
    document: &'a Document,
}

impl CellViewResolver for DocumentCellViewResolver<'_> {
    fn contains_cell(&self, table: &CellTablePath, cell: CellCoordinate) -> bool {
        let (root, owners) = engine_path(table);
        self.document.contains_cell_at(root, &owners, cell.row, cell.column)
    }

    fn cell_paragraph(&self, table: &CellTablePath, cell: CellCoordinate, paragraph: u32) -> Option<&str> {
        let (root, owners) = engine_path(table);
        self.document.cell_paragraph_text_at(root, &owners, cell.row, cell.column, paragraph as usize).ok()
    }
}

impl<'a> DocumentCellViewResolver<'a> {
    pub(crate) fn new(document: &'a Document) -> Self {
        Self { document }
    }

    pub fn read_direct_cell_endnote(
        &self, page: u32, x: f64, y: f64, expected: crate::CellParagraph,
    ) -> Option<crate::DirectCellEndnoteText<'_>> {
        read_direct_cell_endnote(self.document, page, x, y, expected)
    }

    pub fn has_exact_flat_grid(&self, table: &CellTablePath, rows: u16, columns: u16) -> bool {
        let (root, owners) = engine_path(table);
        owners.is_empty()
            && self.document.flat_source_table_size(root, usize::from(rows) * usize::from(columns))
                == Some((rows, columns))
    }

    /// Read a field from page coordinates in this resolver's document revision.
    /// The returned byte offset is relative to the field value.
    pub fn input_field_hit(
        &self, page: u32, x: f64, y: f64,
    ) -> Option<(CellInputField<'a>, usize)> {
        let (field, byte) = self.document.view_cell_input_field(page, x, y)?;
        Some((app_field(field), byte))
    }

    pub fn nested_input_field_hit(
        &self, page: u32, x: f64, y: f64,
    ) -> Option<(CellTablePath, CellInputField<'a>, usize, crate::PageCaretRect)> {
        let (owners, field, byte, caret) = self.document.view_nested_cell_input_field(page, x, y)?;
        let path = app_path(field.address.paragraph.table, &owners)?;
        Some((path, app_field(field), byte, app_caret(caret)))
    }

    pub fn nested_input_field(
        &self, path: &CellTablePath, address: CellInputFieldAddress,
    ) -> Option<CellInputField<'a>> {
        if path.root() != address.paragraph.table {
            return None;
        }
        let (_, owners) = engine_path(path);
        self.document.nested_cell_input_field(rhwp_wrap::CellInputFieldAddress {
            paragraph: super::engine_cell(address.paragraph),
            control: address.control,
            field_id: address.field_id,
        }, &owners).map(app_field)
    }

    pub fn hit(&self, page: u32, x: f64, y: f64) -> Option<(CellTablePath, CellViewLocation, crate::PageCaretRect)> {
        let (position, caret) = self.document.view_cell_hit(page, x, y)?;
        let path = app_path(position.root, &position.owners)?;
        let location = CellViewLocation::Caret {
            cell: CellCoordinate { row: position.row, column: position.column },
            paragraph: position.paragraph.try_into().ok()?, byte: position.byte.try_into().ok()?,
        };
        if validate_cell_view_location(&path, location, self).is_err() {
            let [owner] = position.owners.as_slice() else { return None };
            let cell = CellCoordinate { row: position.row, column: position.column };
            if caret.page_index != page || !self.document.has_horizontal_cell_span_at(
                position.root, std::slice::from_ref(owner), cell.row, cell.column,
            ) {
                return None;
            }
            let (owner_page, bounds) = self.block(&path, cell, cell)?;
            let [bounds] = bounds.as_slice() else { return None };
            if owner_page != page || x < bounds.x || x >= bounds.x + bounds.width
                || y < bounds.y || y >= bounds.y + bounds.height
            {
                return None;
            }
            return Some((path, CellViewLocation::Block { anchor: cell, focus: cell }, app_caret(caret)));
        }
        Some((path, location, app_caret(caret)))
    }

    pub fn caret(&self, path: &CellTablePath, location: CellViewLocation) -> Option<crate::PageCaretRect> {
        let CellViewLocation::Caret { cell, paragraph, byte } = location else { return None };
        self.cell_paragraph(path, cell, paragraph)?.get(..byte as usize)?;
        let (root, owners) = engine_path(path);
        self.document.view_cell_caret(&rhwp_wrap::CellViewPosition {
            root, owners, row: cell.row, column: cell.column, paragraph: paragraph as usize, byte: byte as usize,
        }).map(app_caret)
    }

    pub fn block(
        &self, path: &CellTablePath, anchor: CellCoordinate, focus: CellCoordinate,
    ) -> Option<(u32, Vec<crate::PageRect>)> {
        let (root, owners) = engine_path(path);
        // The block takes whole merged cells, and may run over pages: then the page of its moving
        // end shows its part.
        let ((top, left), (bottom, right)) = super::table_ops::grid(self.document, path)
            .map_or_else(|_| ((anchor.row.min(focus.row), anchor.column.min(focus.column)), (anchor.row.max(focus.row), anchor.column.max(focus.column))),
                |grid| grid.block((anchor.row, anchor.column), (focus.row, focus.column)));
        let mut part = None;
        for page in 0..self.document.view_page_count() {
            let regions = self.document.view_table_regions(page, root, &owners);
            let contains = |target: CellCoordinate| regions.iter().any(|cell| (cell.row, cell.column) == (target.row, target.column));
            let (starts, ends) = (contains(anchor), contains(focus));
            if !ends {
                continue;
            }
            let bounds = regions.iter().filter(|cell| (top..=bottom).contains(&cell.row) && (left..=right).contains(&cell.column))
                .map(|cell| page_rect(cell.bounds)).collect();
            if starts {
                return Some((page, bounds));
            }
            part.get_or_insert((page, bounds));
        }
        part
    }

    /// Every table cell drawn on a page, the cells of a nested table after the cell holding it.
    pub fn page_cells(&self, page: u32) -> Vec<crate::table_ops::PageTableCell> {
        let Some(projected) = self.document.project_table_cells(rhwp_wrap::PageRange(page..page + 1)).ok().and_then(|pages| pages.into_iter().next()) else {
            return Vec::new();
        };
        let mut found: Vec<crate::table_ops::PageTableCell> = Vec::with_capacity(projected.cells.len());
        for cell in &projected.cells {
            let root = cell.owner.ancestors.first().map_or(cell.owner.control, |step| step.control);
            let root = rhwp_wrap::TableAddress { anchor: cell.owner.anchor, control: root };
            let mut owners = Vec::with_capacity(cell.owner.ancestors.len());
            for (depth, step) in cell.owner.ancestors.iter().enumerate() {
                // The cells holding this table were drawn, and listed, before it.
                let Some(holder) = projected.cells.iter().find(|parent| {
                    parent.owner.anchor == cell.owner.anchor && parent.owner.control == step.control && parent.model_cell == step.cell
                        && parent.owner.ancestors.as_slice() == &cell.owner.ancestors[..depth]
                }) else { break };
                let control = cell.owner.ancestors.get(depth + 1).map_or(cell.owner.control, |next| next.control);
                owners.push(rhwp_wrap::NestedTableOwner { row: holder.rows.start as u16, column: holder.columns.start as u16, paragraph: step.paragraph, control });
            }
            if owners.len() != cell.owner.ancestors.len() {
                continue;
            }
            let Some(table) = app_path(root, &owners) else { continue };
            found.push(crate::table_ops::PageTableCell {
                table, row: cell.rows.start as u16, column: cell.columns.start as u16,
                row_span: (cell.rows.end - cell.rows.start) as u16, column_span: (cell.columns.end - cell.columns.start) as u16,
                bounds: page_rect(cell.bounds), fragment: cell.page_fragment,
            });
        }
        found
    }
}

fn app_field(field: rhwp_wrap::CellInputField<'_>) -> CellInputField<'_> {
    let address = CellInputFieldAddress {
        paragraph: app_cell(field.address.paragraph),
        control: field.address.control,
        field_id: field.address.field_id,
    };
    CellInputField { address, bytes: field.bytes, value: field.value }
}

fn app_path(root: rhwp_wrap::TableAddress, owners: &[rhwp_wrap::NestedTableOwner]) -> Option<CellTablePath> {
    let owners = owners.iter().map(|owner| Some(NestedTableOwner {
        cell: CellCoordinate { row: owner.row, column: owner.column },
        paragraph: owner.paragraph.try_into().ok()?, control: owner.control.try_into().ok()?,
    })).collect::<Option<Vec<_>>>()?;
    CellTablePath::new(app_table(root), &owners).ok()
}

pub(super) fn engine_path(table: &CellTablePath) -> (rhwp_wrap::TableAddress, Vec<rhwp_wrap::NestedTableOwner>) {
    let root = engine_table(table.root());
    let owners = table.owners().iter().map(|owner| rhwp_wrap::NestedTableOwner {
        row: owner.cell.row,
        column: owner.cell.column,
        paragraph: owner.paragraph as usize,
        control: owner.control as usize,
    }).collect();
    (root, owners)
}
