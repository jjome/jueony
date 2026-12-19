//! Cell looks and captions as one recorded change each.
use super::*;
use crate::cell_looks::{CaptionEdit, CaptionPlace, CellsEdit, CellsRange, CellsState};

impl<E: DocumentEngine> Editing<E> {
    pub(crate) fn cells_state(&self, document: &EngineDocument<E>, at: &CellsRange) -> Result<CellsState, DocumentError> {
        self.engine.cells_state(&document.document, at)
    }

    pub(crate) fn edit_cells(
        &self, document: &mut EngineDocument<E>, version: DocumentVersion, at: &CellsRange, edits: &[CellsEdit],
    ) -> Result<DocumentVersion, DocumentError> {
        if document.version() != version {
            return Err(DocumentError::StaleVersion);
        }
        self.record_optional_change(document, |engine, document| {
            engine.edit_cells(document, at, edits).map(|changed| ((), changed))
        }).map(|(version, ())| version)
    }

    pub(crate) fn caption_state(
        &self, document: &EngineDocument<E>, owner: BodyObjectAddress,
    ) -> Result<Option<(CaptionPlace, Vec<String>)>, DocumentError> {
        self.engine.caption_state(&document.document, owner)
    }

    pub(crate) fn edit_caption(
        &self, document: &mut EngineDocument<E>, version: DocumentVersion, owner: BodyObjectAddress, edit: &CaptionEdit,
    ) -> Result<DocumentVersion, DocumentError> {
        if document.version() != version {
            return Err(DocumentError::StaleVersion);
        }
        self.record_optional_change(document, |engine, document| {
            engine.edit_caption(document, owner, edit).map(|changed| ((), changed))
        }).map(|(version, ())| version)
    }
}
