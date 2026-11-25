use super::Preview;
use crate::agent_review::{AgentEditError, body_paragraph_format::{ParagraphFormatContext, BodyParagraphFormatReview},
    next_paragraph_style::NextStyleScope};
use crate::agent_review::body_paragraph_format::ParagraphFormatChoice;

impl Preview {
    fn agent_body_paragraph_format_context(&self, scope: NextStyleScope) -> Result<ParagraphFormatContext, AgentEditError> {
        if self.cell_focus.is_some() || self.cell_view_active() || self.block_selection_active()
            || self.picture_focus.is_some() || self.rectangle_focus.is_some() || self.rectangle_pair_focus.is_some()
            || self.equation_focus.is_some() || self.text_box_focus.is_some() || self.merged_cell.is_some()
            || self.pending_high_surrogate.is_some()
        {
            return Err(AgentEditError::ProtectedRange);
        }
        if self.selection.anchor().is_some_and(|anchor| anchor != self.caret) {
            return Err(AgentEditError::OutsideScope);
        }
        Ok(ParagraphFormatContext {
            version: self.version,
            caret: self.caret,
            scope,
            format: self.preferred_format(),
        })
    }

    pub(crate) fn prepare_body_paragraph_format_review(&self, scope: NextStyleScope, choice: ParagraphFormatChoice)
        -> Result<BodyParagraphFormatReview, AgentEditError>
    {
        BodyParagraphFormatReview::prepare(&self.editor, self.agent_body_paragraph_format_context(scope)?, choice)
    }

    pub(crate) fn check_body_paragraph_format_review(&self, scope: NextStyleScope, review: &BodyParagraphFormatReview)
        -> Result<(), AgentEditError>
    {
        review.check(&self.editor, &self.agent_body_paragraph_format_context(scope)?)
    }

    pub(crate) fn apply_body_paragraph_format_review(&mut self, scope: NextStyleScope, review: BodyParagraphFormatReview)
        -> Result<(), AgentEditError>
    {
        let context = self.agent_body_paragraph_format_context(scope)?;
        let version = review.apply(&mut self.editor, context)?;
        self.refresh_formatted_body(version);
        Ok(())
    }
}
