use std::sync::Arc;

use jueony_editor_native::{DocumentError, DocumentVersion, TextPosition};

use super::Preview;

pub(crate) struct MasterLineAgentReview {
    owner: Arc<()>,
    target: (DocumentVersion, TextPosition),
    page: u32,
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

    pub(crate) fn scope(&self) -> (u32, jueony_editor_native::Paragraph) {
        (self.page, self.target.1.paragraph)
    }

    pub(crate) fn respond(self, accepted: bool) -> Option<ApprovedMasterLine> {
        accepted.then_some(ApprovedMasterLine(self))
    }

    /// The approval text, written with its structure unit.
    pub(crate) fn review_text(&self) -> crate::agent_review::AgentReviewText {
        let text = self.structured();
        crate::agent_review::AgentReviewText { before: text.before, after: text.after, changed: 1 }
    }

    /// The one-line master page text of the owning section, for the structure list.
    pub(crate) fn structure_units(&self) -> Vec<crate::review_structure::StructureUnit> {
        self.structured().units
    }

    fn structured(&self) -> crate::review_structure::BuiltReviewText {
        use crate::review_structure::{ReviewTextBuilder, StructureKind, StructureUnit};
        let anchor = self.target.1.paragraph;
        let location = format!("{}구역 바탕쪽 · 기준 {}쪽 · 본문 {}문단", anchor.section + 1, self.page + 1, anchor.index + 1);
        let (before, after) = (self.before.as_deref(), self.after.as_deref());
        let unit = match (before, after) {
            (None, Some(after)) => StructureUnit::insert(StructureKind::MasterPage, &location, after),
            (Some(before), None) => StructureUnit::delete(StructureKind::MasterPage, &location, before),
            (before, after) => StructureUnit::replace(StructureKind::MasterPage, &location,
                before.unwrap_or_default(), after.unwrap_or_default()),
        };
        let describe = |text: Option<&str>| match text {
            Some(text) => format!("\n바탕쪽 문구 1개\n{text}"),
            None => "\n바탕쪽 문구 없음".to_owned(),
        };
        let mut text = ReviewTextBuilder::default();
        text.unit(unit).both(&location).sides(&describe(before), &describe(after));
        text.finish()
    }
}

impl Preview {
    fn master_line_review_page(&self, target: (DocumentVersion, TextPosition)) -> Result<u32, DocumentError> {
        let page = self.editor.caret_rect(target.0, target.1)?.page_index;
        if self.page().map(|displayed| displayed.index) != Some(page) {
            return Err(DocumentError::StaleVersion);
        }
        Ok(page)
    }

    pub(crate) fn review_agent_master_line(&self, after: String) -> Result<MasterLineAgentReview, DocumentError> {
        if after.is_empty() || after.chars().count() > 4000 || after.chars().any(|character| character.is_control() || matches!(character, '\u{2028}' | '\u{2029}')) {
            return Err(DocumentError::InvalidRange);
        }
        let (target, before) = self.current_master_line()?;
        if before.as_deref() == Some(after.as_str()) {
            return Err(DocumentError::InvalidRange);
        }
        let page = self.master_line_review_page(target)?;
        Ok(MasterLineAgentReview { owner: self.editor.review_identity(), target, page, before, after: Some(after) })
    }

    pub(crate) fn review_agent_master_line_deletion(&self) -> Result<MasterLineAgentReview, DocumentError> {
        let (target, before) = self.current_master_line()?;
        if before.as_deref().is_none_or(|text| text.is_empty() || text.contains(['\u{2028}', '\u{2029}'])) {
            return Err(DocumentError::Unsupported);
        }
        let page = self.master_line_review_page(target)?;
        Ok(MasterLineAgentReview { owner: self.editor.review_identity(), target, page, before, after: None })
    }

    pub(crate) fn check_agent_master_line(&self, review: &MasterLineAgentReview) -> bool {
        Arc::ptr_eq(&review.owner, &self.editor.review_identity())
            && self.current_master_line().is_ok_and(|(target, before)| target == review.target && before == review.before)
            && self.page().map(|page| page.index) == Some(review.page)
            && crate::agent_review::verify_bound_source(&self.editor, review.target.0).is_ok()
    }

    pub(crate) fn apply_agent_master_line(&mut self, approval: ApprovedMasterLine) -> Result<(), DocumentError> {
        let review = approval.0;
        if !self.check_agent_master_line(&review) {
            return Err(DocumentError::StaleVersion);
        }
        self.apply_master_line(review.target, review.after.as_deref())
    }
}
