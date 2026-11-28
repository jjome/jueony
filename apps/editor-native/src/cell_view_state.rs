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
        let paragraph_bytes = validate_cell_view_location(&table, location, resolver)?;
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
        if !self.is_valid() || validate_cell_view_location(&self.table, self.location, resolver)? != self.paragraph_bytes {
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

pub(crate) fn validate_cell_view_location(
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
