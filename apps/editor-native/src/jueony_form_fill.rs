//! N040 Agent: the document port entry for one reviewed form fill. The library's form agent
//! stages the same edits on a copy before the live document receives them.
use super::*;
use crate::editing::form_fill_edits::FormFillEdits;

impl Jueony {
    /// Replaces every reviewed `{{항목}}` marker at `version` as one revision and one Undo step.
    /// A failed replacement leaves the document, its revision and its history as they were.
    pub(crate) fn fill_form_markers(
        &mut self, version: DocumentVersion, edits: &FormFillEdits,
    ) -> Result<DocumentVersion, DocumentError> {
        self.host.fill_form_markers(version, edits)
    }
}
