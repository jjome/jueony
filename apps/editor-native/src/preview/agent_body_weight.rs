use super::Preview;
use crate::agent_review::{AgentEditError, body_weight::{BodyWeightContext, BodyWeightReview},
    document_error, next_paragraph_style::NextStyleScope};
use jueony_editor_native::FontWeight;

impl Preview {
    fn agent_body_weight_context(&self, scope: NextStyleScope) -> Result<BodyWeightContext, AgentEditError> {
        if self.cell_focus.is_some() || self.cell_view_active() || self.block_selection_active()
            || self.picture_focus.is_some() || self.rectangle_focus.is_some() || self.rectangle_pair_focus.is_some()
            || self.equation_focus.is_some() || self.text_box_focus.is_some() || self.merged_cell.is_some()
            || self.pending_high_surrogate.is_some()
        {
            return Err(AgentEditError::ProtectedRange);
        }
        if self.selected_bytes().map_err(document_error)?.is_none() {
            return Err(AgentEditError::OutsideScope);
        }
        Ok(BodyWeightContext {
            version: self.version,
            caret: self.caret,
            anchor: self.selection.anchor().ok_or(AgentEditError::OutsideScope)?,
            scope,
            format: self.preferred_format(),
        })
    }

    pub(crate) fn prepare_body_weight_review(&self, scope: NextStyleScope, weight: FontWeight)
        -> Result<BodyWeightReview, AgentEditError>
    {
        BodyWeightReview::prepare(&self.editor, self.agent_body_weight_context(scope)?, weight)
    }

    pub(crate) fn check_body_weight_review(&self, scope: NextStyleScope, review: &BodyWeightReview)
        -> Result<(), AgentEditError>
    {
        review.check(&self.editor, &self.agent_body_weight_context(scope)?)
    }

    pub(crate) fn apply_body_weight_review(&mut self, scope: NextStyleScope, review: BodyWeightReview)
        -> Result<(), AgentEditError>
    {
        let context = self.agent_body_weight_context(scope)?;
        let version = review.apply(&mut self.editor, context)?;
        self.refresh_formatted_body(version);
        Ok(())
    }
}
