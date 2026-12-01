use super::*;
use jueony_editor_native::business_template::draft_agent::{DraftAgentError, DraftInsertReview, FilledDraft};

impl Preview {
    /// G089: stages a filled draft at the empty body paragraph captured before the model turn.
    pub(crate) fn prepare_agent_basic_draft(
        &self, captured: (DocumentVersion, TextPosition), draft: &FilledDraft,
    ) -> Result<DraftInsertReview, DraftAgentError> {
        if self.agent_body_insert_position().map_err(|_| DraftAgentError::ChangedContext)? != captured {
            return Err(DraftAgentError::ChangedContext);
        }
        DraftInsertReview::prepare(&self.editor, captured.0, captured.1, self.preferred_format(), draft)
    }

    /// Inserts the approved draft at the reviewed revision and caret as one undoable edit.
    pub(crate) fn apply_agent_basic_draft(&mut self, review: DraftInsertReview) -> Result<(), DraftAgentError> {
        let (version, at) = self.agent_body_insert_position().map_err(|_| DraftAgentError::ChangedContext)?;
        let receipt = review.apply(&mut self.editor, version, at)?;
        self.apply_edit(Ok(receipt));
        Ok(())
    }
}
