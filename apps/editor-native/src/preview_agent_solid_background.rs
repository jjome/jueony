use jueony_editor_native::{
    DocumentVersion, TextPosition,
    macro_replay::{ApprovedSectionBackground, ReplayError, SectionBackgroundChange, SectionBackgroundProposal},
};

use super::Preview;

/// Internal typed proposal for setting the active body's section to a single RGB color.
pub(crate) struct SolidBackgroundAgentReview {
    captured: (DocumentVersion, TextPosition),
    proposal: SectionBackgroundProposal,
    owner: std::sync::Arc<()>,
}

pub(crate) struct ApprovedSolidBackgroundAgentReview {
    captured: (DocumentVersion, TextPosition),
    proposal: ApprovedSectionBackground,
}

impl SolidBackgroundAgentReview {
    pub(crate) fn review(&self) -> SectionBackgroundChange {
        self.proposal.review()
    }

    pub(crate) fn respond(self, accepted: bool) -> Option<ApprovedSolidBackgroundAgentReview> {
        accepted.then(|| ApprovedSolidBackgroundAgentReview {
            captured: self.captured, proposal: self.proposal.approve(),
        })
    }

    /// The approval text, written with its structure unit.
    pub(crate) fn review_text(&self) -> crate::agent_review::AgentReviewText {
        let text = self.structured();
        crate::agent_review::AgentReviewText { before: text.before, after: text.after, changed: 1 }
    }

    /// The solid background colour of the current section, for the structure list.
    pub(crate) fn structure_units(&self) -> Vec<crate::review_structure::StructureUnit> {
        self.structured().units
    }

    fn structured(&self) -> crate::review_structure::BuiltReviewText {
        use crate::review_structure::{ReviewTextBuilder, StructureKind, StructureUnit};
        let change = self.review();
        let location = format!("구역 {}", change.section + 1);
        let describe = |color: Option<[u8; 3]>| format!("단색 배경 {}",
            color.map(|[r, g, b]| format!("#{r:02X}{g:02X}{b:02X}")).unwrap_or_else(|| "배경 없음".into()));
        let (before, after) = (describe(change.before), describe(change.after));
        let unit = match (change.before, change.after) {
            (None, Some(_)) => StructureUnit::insert(StructureKind::Section, &location, &after),
            (Some(_), None) => StructureUnit::delete(StructureKind::Section, &location, &before),
            _ => StructureUnit::replace(StructureKind::Section, &location, &before, &after),
        };
        let mut text = ReviewTextBuilder::default();
        text.unit(unit).both(&location).both(" · ").sides(&before, &after);
        text.finish()
    }
}

impl Preview {
    pub(crate) fn review_agent_solid_background(
        &self, color: [u8; 3],
    ) -> Result<SolidBackgroundAgentReview, ReplayError> {
        let (captured, _) = self.current_solid_background(None)
            .map_err(|_| ReplayError::ChangedSectionBackground)?;
        let proposal = self.preview_background_recording(captured, Some(color))?;
        Ok(SolidBackgroundAgentReview { captured, proposal, owner: self.editor.review_identity() })
    }

    pub(crate) fn check_agent_solid_background(&self, review: &SolidBackgroundAgentReview) -> bool {
        std::sync::Arc::ptr_eq(&review.owner, &self.editor.review_identity())
            && self.current_solid_background(None).ok() == Some((review.captured, review.review().before))
            && crate::agent_review::verify_bound_source(&self.editor, review.captured.0).is_ok()
    }

    pub(crate) fn apply_agent_solid_background(
        &mut self, approved: ApprovedSolidBackgroundAgentReview,
    ) -> Result<(), ReplayError> {
        if self.body_insertion().ok() != Some(approved.captured)
            || crate::agent_review::verify_bound_source(&self.editor, approved.captured.0).is_err()
        {
            return Err(ReplayError::ChangedSectionBackground);
        }
        let version = approved.proposal.apply(&mut self.editor, approved.captured.0)?;
        self.cancel_pending_input();
        self.refresh_formatted_body(version);
        Ok(())
    }
}
