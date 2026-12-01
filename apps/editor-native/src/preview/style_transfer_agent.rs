//! N011 Agent path: the live-document side of a paragraph style import.
//! The review, preflight and single apply come from `agent_review::style_import`.

use super::Preview;
use crate::agent_review::{
    AgentEditError, AgentReviewText,
    next_paragraph_style::NextStyleScope,
    style_import::{ApprovedStyleImport, StyleImportCall, StyleImportReview, StyleImportSource},
};

impl Preview {
    pub(crate) fn review_style_import(
        &self, scope: NextStyleScope, source: StyleImportSource, call: &StyleImportCall,
    ) -> Result<(StyleImportReview, AgentReviewText), AgentEditError> {
        if self.cell_view_active() {
            return Err(AgentEditError::ProtectedRange);
        }
        StyleImportReview::capture(&self.editor, self.version, scope, self.preferred_format(), source, call)
    }

    pub(crate) fn apply_style_import(
        &mut self, approval: ApprovedStyleImport, scope: NextStyleScope,
    ) -> Result<(), AgentEditError> {
        let version = approval.apply(&mut self.editor, self.version, scope)?;
        self.refresh_formatted_body(version);
        Ok(())
    }
}
