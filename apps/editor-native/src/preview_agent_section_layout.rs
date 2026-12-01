use crate::agent_review::AgentEditError;
use crate::agent_review::section_layout::{SectionLayoutChange, SectionLayoutReview, SectionLayoutTarget};

use super::Preview;

impl Preview {
    /// NR-13: captures the locally chosen section layout change of the active section and
    /// dry-runs it on a saved same-format copy before anything is sent.
    pub(crate) fn capture_agent_section_layout(
        &self, tab: Option<u64>, change: SectionLayoutChange,
    ) -> Result<SectionLayoutTarget, AgentEditError> {
        let review = SectionLayoutReview::capture(&self.editor, self.version, self.active_section(), change)?;
        review.preflight(&self.editor)?;
        Ok(SectionLayoutTarget { tab, review })
    }

    pub(crate) fn check_agent_section_layout(
        &self, tab: Option<u64>, target: &SectionLayoutTarget,
    ) -> Result<(), AgentEditError> {
        if tab != target.tab {
            return Err(AgentEditError::ChangedContext);
        }
        target.review.check(&self.editor, self.version, self.active_section())
    }

    /// Applies the approved change once, after the rechecks and a fresh dry run.
    pub(crate) fn apply_agent_section_layout(
        &mut self, tab: Option<u64>, target: SectionLayoutTarget,
    ) -> Result<bool, AgentEditError> {
        self.check_agent_section_layout(tab, &target)?;
        target.review.preflight(&self.editor)?;
        let section = self.active_section();
        let updated = target.review.apply(&mut self.editor, self.version, section)?;
        if updated == self.version {
            return Ok(false);
        }
        self.cancel_pending_input();
        if target.review.changes_paper() {
            self.publish_page_setup(updated);
        } else {
            self.refresh_formatted_body(updated);
        }
        Ok(true)
    }
}
