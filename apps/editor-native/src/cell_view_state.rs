use serde::{Deserialize, Serialize};

use crate::{CellTextPosition, Paragraph, TableAddress};

use super::{DocumentContentFingerprint, ViewPreferencesError};

const MAX_NESTING: usize = 8;

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CellDocumentFingerprint {
    pub(super) scope: [u8; 32],
    pub(super) content: DocumentContentFingerprint,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CellCoordinate {
    pub row: u16,
    pub column: u16,
}

/// The cell, paragraph and control that own the next table in the path.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NestedTableOwner {
    pub cell: CellCoordinate,
    pub paragraph: u32,
    pub control: u32,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CellTablePath {
    section: u32,
    paragraph: u32,
    control: u32,
    owners: Vec<NestedTableOwner>,
}

impl CellTablePath {
    pub fn new(root: TableAddress, owners: &[NestedTableOwner]) -> Result<Self, ViewPreferencesError> {
        if owners.len() > MAX_NESTING {
            return Err(ViewPreferencesError::InvalidCellPath);
        }
        let narrow = |value| u32::try_from(value).map_err(|_| ViewPreferencesError::InvalidCellPath);
        Ok(Self {
            section: narrow(root.anchor.section)?,
            paragraph: narrow(root.anchor.index)?,
            control: narrow(root.control)?,
            owners: owners.to_vec(),
        })
    }

    pub fn root(&self) -> TableAddress {
        TableAddress {
            anchor: Paragraph { section: self.section as usize, index: self.paragraph as usize },
            control: self.control as usize,
        }
    }

    pub fn owners(&self) -> &[NestedTableOwner] {
        &self.owners
    }
}

/// Resolve the exact root and every owner in the current model revision.
pub trait CellViewResolver {
    fn contains_cell(&self, table: &CellTablePath, cell: CellCoordinate) -> bool;
    fn cell_paragraph(&self, table: &CellTablePath, cell: CellCoordinate, paragraph: u32) -> Option<&str>;
}

/// Read-only resolver borrowed from the exact open document revision.
pub struct EngineCellViewResolver<'a> {
    pub(crate) document: &'a rhwp_wrap::Document,
}

impl CellViewResolver for EngineCellViewResolver<'_> {
    fn contains_cell(&self, table: &CellTablePath, cell: CellCoordinate) -> bool {
        let (root, owners) = engine_path(table);
        self.document.contains_cell_at(root, &owners, cell.row, cell.column)
    }

    fn cell_paragraph(&self, table: &CellTablePath, cell: CellCoordinate, paragraph: u32) -> Option<&str> {
        let (root, owners) = engine_path(table);
        self.document.cell_paragraph_text_at(root, &owners, cell.row, cell.column, paragraph as usize).ok()
    }
}

impl EngineCellViewResolver<'_> {
    pub fn read_direct_cell_endnote(
        &self, page: u32, x: f64, y: f64, expected: crate::CellParagraph,
    ) -> Option<rhwp_wrap::DirectCellEndnoteText<'_>> {
        let expected = rhwp_wrap::CellParagraph {
            table: crate::adapters::engine_table(expected.table),
            row: expected.row, column: expected.column, paragraph: expected.paragraph,
        };
        self.document.direct_cell_endnote_selection_source(page, x, y, expected)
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
    ) -> Option<(crate::field_editing::CellInputField<'_>, usize)> {
        use crate::field_editing::{CellInputField, CellInputFieldAddress};

        let (field, byte) = self.document.view_cell_input_field(page, x, y)?;
        let address = CellInputFieldAddress {
            paragraph: crate::adapters::app_cell(field.address.paragraph),
            control: field.address.control,
            field_id: field.address.field_id,
        };
        Some((CellInputField { address, bytes: field.bytes, value: field.value }, byte))
    }

    pub fn hit(&self, page: u32, x: f64, y: f64) -> Option<(CellTablePath, CellViewLocation, crate::PageCaretRect)> {
        let (position, caret) = self.document.view_cell_hit(page, x, y)?;
        let owners = position.owners.iter().map(|owner| Some(NestedTableOwner {
            cell: CellCoordinate { row: owner.row, column: owner.column },
            paragraph: owner.paragraph.try_into().ok()?, control: owner.control.try_into().ok()?,
        })).collect::<Option<Vec<_>>>()?;
        let path = CellTablePath::new(crate::adapters::app_table(position.root), &owners).ok()?;
        let location = CellViewLocation::Caret {
            cell: CellCoordinate { row: position.row, column: position.column },
            paragraph: position.paragraph.try_into().ok()?, byte: position.byte.try_into().ok()?,
        };
        if validate_location(&path, location, self).is_err() {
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
        for page in 0..self.document.view_page_count() {
            let regions = self.document.view_table_regions(page, root, &owners);
            let contains = |target: CellCoordinate| regions.iter().any(|cell| (cell.row, cell.column) == (target.row, target.column));
            if !contains(anchor) || !contains(focus) {
                continue;
            }
            let rows = anchor.row.min(focus.row)..=anchor.row.max(focus.row);
            let columns = anchor.column.min(focus.column)..=anchor.column.max(focus.column);
            let bounds = regions.iter().filter(|cell| rows.contains(&cell.row) && columns.contains(&cell.column))
                .map(|cell| crate::adapters::page_rect(cell.bounds)).collect();
            return Some((page, bounds));
        }
        None
    }
}

fn app_caret(caret: rhwp_wrap::CaretRect) -> crate::PageCaretRect {
    crate::PageCaretRect { page_index: caret.page_index, x: caret.x, y: caret.y, height: caret.height }
}

fn engine_path(table: &CellTablePath) -> (rhwp_wrap::TableAddress, Vec<rhwp_wrap::NestedTableOwner>) {
    let root = crate::adapters::engine_table(table.root());
    let owners = table.owners().iter().map(|owner| rhwp_wrap::NestedTableOwner {
        row: owner.cell.row,
        column: owner.cell.column,
        paragraph: owner.paragraph as usize,
        control: owner.control as usize,
    }).collect();
    (root, owners)
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum CellViewLocation {
    Caret { cell: CellCoordinate, paragraph: u32, byte: u32 },
    Block { anchor: CellCoordinate, focus: CellCoordinate },
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StoredCellSelection {
    fingerprint: CellDocumentFingerprint,
    table: CellTablePath,
    location: CellViewLocation,
    paragraph_bytes: Option<u32>,
}

impl StoredCellSelection {
    pub fn capture_root_caret(
        fingerprint: CellDocumentFingerprint,
        position: CellTextPosition,
        resolver: &impl CellViewResolver,
    ) -> Result<Self, ViewPreferencesError> {
        let narrow = |value| u32::try_from(value).map_err(|_| ViewPreferencesError::InvalidCellPath);
        let table = CellTablePath::new(position.paragraph.table, &[])?;
        let location = CellViewLocation::Caret {
            cell: CellCoordinate { row: position.paragraph.row, column: position.paragraph.column },
            paragraph: narrow(position.paragraph.paragraph)?,
            byte: narrow(position.byte)?,
        };
        Self::capture(fingerprint, table, location, resolver)
    }

    pub fn capture(
        fingerprint: CellDocumentFingerprint,
        table: CellTablePath,
        location: CellViewLocation,
        resolver: &impl CellViewResolver,
    ) -> Result<Self, ViewPreferencesError> {
        if table.owners.len() > MAX_NESTING {
            return Err(ViewPreferencesError::InvalidCellPath);
        }
        let paragraph_bytes = validate_location(&table, location, resolver)?;
        Ok(Self { fingerprint, table, location, paragraph_bytes })
    }

    pub fn restore(
        &self,
        current: CellDocumentFingerprint,
        resolver: &impl CellViewResolver,
    ) -> Result<(&CellTablePath, CellViewLocation), ViewPreferencesError> {
        if current != self.fingerprint {
            return Err(ViewPreferencesError::DocumentChanged);
        }
        if !self.is_valid() || validate_location(&self.table, self.location, resolver)? != self.paragraph_bytes {
            return Err(ViewPreferencesError::InvalidCellPath);
        }
        Ok((&self.table, self.location))
    }

    pub(super) fn is_valid(&self) -> bool {
        self.table.owners.len() <= MAX_NESTING && match (self.location, self.paragraph_bytes) {
            (CellViewLocation::Caret { byte, .. }, Some(length)) => byte <= length,
            (CellViewLocation::Block { .. }, None) => true,
            _ => false,
        }
    }

    pub(super) fn scope(&self) -> [u8; 32] {
        self.fingerprint.scope
    }
}

fn validate_location(
    table: &CellTablePath,
    location: CellViewLocation,
    resolver: &impl CellViewResolver,
) -> Result<Option<u32>, ViewPreferencesError> {
    let invalid = ViewPreferencesError::InvalidCellPath;
    match location {
        CellViewLocation::Caret { cell, paragraph, byte } => {
            let text = resolver.cell_paragraph(table, cell, paragraph).ok_or(invalid)?;
            if !text.is_char_boundary(byte as usize) {
                return Err(ViewPreferencesError::InvalidCellPath);
            }
            Ok(Some(u32::try_from(text.len()).map_err(|_| ViewPreferencesError::InvalidCellPath)?))
        }
        CellViewLocation::Block { anchor, focus } => {
            if !resolver.contains_cell(table, anchor) || !resolver.contains_cell(table, focus) {
                return Err(invalid);
            }
            Ok(None)
        }
    }
}
