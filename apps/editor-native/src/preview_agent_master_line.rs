use std::sync::Arc;

use jueony_editor_native::{DocumentError, DocumentVersion, TextPosition};

use super::Preview;

pub(crate) struct MasterLineAgentReview {
    owner: Arc<()>,
    target: (DocumentVersion, TextPosition),
    before: Option<String>,
    after: Option<String>,
}

pub(crate) struct ApprovedMasterLine(MasterLineAgentReview);

impl MasterLineAgentReview {
    pub(crate) fn comparison(&self) -> (Option<&str>, Option<&str>) {
        (self.before.as_deref(), self.after.as_deref())
    }

    pub(crate) fn is_deletion(&self) -> bool {
        self.after.is_none()
    }

    pub(crate) fn section(&self) -> usize {
        self.target.1.paragraph.section
    }

    pub(crate) fn respond(self, accepted: bool) -> Option<ApprovedMasterLine> {
        accepted.then_some(ApprovedMasterLine(self))
    }
}

impl Preview {
    pub(crate) fn review_agent_master_line(&self, after: String) -> Result<MasterLineAgentReview, DocumentError> {
        if after.is_empty() || after.chars().count() > 4000 || after.chars().any(|character| character.is_control() || matches!(character, '\u{2028}' | '\u{2029}')) {
            return Err(DocumentError::InvalidRange);
        }
        let (target, before) = self.current_master_line()?;
        if before.as_deref() == Some(after.as_str()) {
            return Err(DocumentError::InvalidRange);
        }
        Ok(MasterLineAgentReview { owner: self.editor.review_identity(), target, before, after: Some(after) })
    }

    pub(crate) fn review_agent_master_line_deletion(&self) -> Result<MasterLineAgentReview, DocumentError> {
        let (target, before) = self.current_master_line()?;
        if before.as_deref().is_none_or(|text| text.is_empty() || text.contains(['\u{2028}', '\u{2029}'])) {
            return Err(DocumentError::Unsupported);
        }
        Ok(MasterLineAgentReview { owner: self.editor.review_identity(), target, before, after: None })
    }

    pub(crate) fn check_agent_master_line(&self, review: &MasterLineAgentReview) -> bool {
        Arc::ptr_eq(&review.owner, &self.editor.review_identity())
            && self.current_master_line().is_ok_and(|(target, before)| target == review.target && before == review.before)
    }

    pub(crate) fn apply_agent_master_line(&mut self, approval: ApprovedMasterLine) -> Result<(), DocumentError> {
        let review = approval.0;
        if !Arc::ptr_eq(&review.owner, &self.editor.review_identity()) {
            return Err(DocumentError::StaleVersion);
        }
        if self.current_master_line()? != (review.target, review.before) {
            return Err(DocumentError::StaleVersion);
        }
        self.apply_master_line(review.target, review.after.as_deref())
    }
}
