//! The document port's entries for cell looks and captions.
use super::*;
use crate::cell_looks::{CaptionEdit, CaptionPlace, CellsEdit, CellsRange, CellsState};

impl Jueony {
    /// What a rectangle of cells looks like and how it is set.
    pub fn cells_state(&self, version: DocumentVersion, at: &CellsRange) -> Result<CellsState, DocumentError> {
        self.host.cells_state(version, at)
    }

    /// Applies `edits` to a rectangle of cells as one edit; the same version when nothing changed.
    pub fn edit_cells(&mut self, version: DocumentVersion, at: &CellsRange, edits: &[CellsEdit]) -> Result<DocumentVersion, DocumentError> {
        self.host.edit_cells(version, at, edits)
    }

    /// Where a body object's caption stands and what its paragraphs read; `None` without one.
    pub fn caption_state(
        &self, version: DocumentVersion, owner: BodyObjectAddress,
    ) -> Result<Option<(CaptionPlace, Vec<String>)>, DocumentError> {
        self.host.caption_state(version, owner)
    }

    /// Makes, moves, numbers, rewrites or takes away a body object's caption as one edit.
    pub fn edit_caption(&mut self, version: DocumentVersion, owner: BodyObjectAddress, edit: &CaptionEdit) -> Result<DocumentVersion, DocumentError> {
        self.host.edit_caption(version, owner, edit)
    }
}
