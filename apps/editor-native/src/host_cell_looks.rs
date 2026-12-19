//! Cell looks and captions: routing to the addressed document.
use super::*;
use crate::cell_looks::{CaptionEdit, CaptionPlace, CellsEdit, CellsRange, CellsState};

impl Host {
    pub(crate) fn cells_state(&self, version: DocumentVersion, at: &CellsRange) -> Result<CellsState, DocumentError> {
        self.editing.cells_state(self.current_document(version)?, at)
    }

    pub(crate) fn edit_cells(&mut self, version: DocumentVersion, at: &CellsRange, edits: &[CellsEdit]) -> Result<DocumentVersion, DocumentError> {
        let document = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.edit_cells(document, version, at, edits)
    }

    pub(crate) fn caption_state(
        &self, version: DocumentVersion, owner: crate::BodyObjectAddress,
    ) -> Result<Option<(CaptionPlace, Vec<String>)>, DocumentError> {
        self.editing.caption_state(self.current_document(version)?, owner)
    }

    pub(crate) fn edit_caption(
        &mut self, version: DocumentVersion, owner: crate::BodyObjectAddress, edit: &CaptionEdit,
    ) -> Result<DocumentVersion, DocumentError> {
        let document = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.edit_caption(document, version, owner, edit)
    }
}
