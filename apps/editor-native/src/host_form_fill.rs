//! N040 Agent: host routing for one reviewed form fill committed as one Undo step.
use super::*;
use crate::editing::form_fill_edits::FormFillEdits;

impl Host {
    pub(crate) fn fill_form_markers(
        &mut self, version: DocumentVersion, edits: &FormFillEdits,
    ) -> Result<DocumentVersion, DocumentError> {
        let document = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.fill_form_markers(document, version, edits)
    }
}
