use super::*;
use jueony_editor_native::business_form::agent::{ApprovedFormFill, FormAgentError, FormAgentReview, FormAgentTarget};

impl Preview {
    /// N040: reads the `{{항목}}` markers of the open document at its current revision.
    pub(crate) fn capture_agent_form_fill(&self) -> Result<FormAgentTarget, FormAgentError> {
        FormAgentTarget::capture(&self.editor, self.version, self.preferred_format())
    }

    /// N040: stages the model's values on a saved and reopened copy. The live document is not changed.
    pub(crate) fn stage_agent_form_fill(
        &self, target: &FormAgentTarget, values: &std::collections::BTreeMap<String, String>,
    ) -> Result<FormAgentReview, FormAgentError> {
        if target.version() != self.version {
            return Err(FormAgentError::ChangedContext);
        }
        target.stage(&self.editor, values)
    }

    /// N040: commits the approved fill at the reviewed revision as one undoable edit.
    pub(crate) fn apply_agent_form_fill(&mut self, approved: ApprovedFormFill) -> Result<(), FormAgentError> {
        let version = approved.apply(&mut self.editor, self.version)?;
        let caret = self.adjusted_caret(version);
        self.cancel_pending_input();
        self.apply_edit(Ok(EditReceipt { version, caret }));
        Ok(())
    }
}
