//! N040 Agent: the document port entry for one reviewed form fill. The library's form agent
//! stages the same edits on a copy before the live document receives them.
use super::*;
use crate::adapters::form_projection::{StoryFormProjection, TableFormProjection};
use crate::editing::form_fill_edits::{FormFillEdits, FormReadBack, FormReadBackRefused, FormReadKind};

/// The filled form as the engine reads it back before the fill is recorded.
pub(crate) type FormFillReadBack = FormReadBack<TableFormProjection, StoryFormProjection>;

impl Jueony {
    /// Replaces every reviewed `{{항목}}` marker at `version`, reads the form back through `read`
    /// and records one revision and one Undo step only when `accept` approves it. A failed
    /// replacement or a refused read-back leaves the document, its revision and both history
    /// stacks as they were.
    pub(crate) fn fill_form_markers(
        &mut self, version: DocumentVersion, edits: &FormFillEdits, read: FormReadKind,
        accept: impl FnOnce(FormFillReadBack) -> bool,
    ) -> Result<Result<DocumentVersion, FormReadBackRefused>, DocumentError> {
        self.host.fill_form_markers(version, edits, read, accept)
    }
}
