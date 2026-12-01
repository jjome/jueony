//! N040 Agent: host routing for one reviewed form fill committed as one Undo step.
use super::*;
use crate::editing::form_fill_edits::{FormFillEdits, FormReadBack, FormReadBackRefused, FormReadKind};
use crate::adapters::form_projection::{StoryFormProjection, TableFormProjection};

impl Host {
    pub(crate) fn fill_form_markers(
        &mut self, version: DocumentVersion, edits: &FormFillEdits, read: FormReadKind,
        accept: impl FnOnce(FormReadBack<TableFormProjection, StoryFormProjection>) -> bool,
    ) -> Result<Result<DocumentVersion, FormReadBackRefused>, DocumentError> {
        let document = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.fill_form_markers(document, version, edits, read, accept)
    }
}
