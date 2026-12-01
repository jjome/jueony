use super::*;
use crate::agent_review::{AgentReviewText, document_error, verify_bound_source};

pub(crate) struct SectionColumnsTarget {
    owner: Arc<()>,
    tab: u64,
    at: (DocumentVersion, TextPosition),
    page: u32,
    current: (u8, PageLength),
}

pub(crate) struct SectionColumnsReview {
    target: SectionColumnsTarget,
    next: (u8, PageLength),
}

impl SectionColumnsTarget {
    pub(crate) fn initial(&self) -> (usize, (u8, PageLength)) {
        (self.at.1.paragraph.section + 1, self.current)
    }
}

impl SectionColumnsReview {
    pub(crate) fn comparison(&self) -> AgentReviewText {
        let text = self.structured();
        AgentReviewText { before: text.before, after: text.after, changed: 1 }
    }

    /// The column count and gap of the current section that change, for the structure list.
    pub(crate) fn structure_units(&self) -> Vec<crate::review_structure::StructureUnit> {
        self.structured().units
    }

    /// Writes the approval text and places a unit at the count and at the gap when each changes.
    fn structured(&self) -> crate::review_structure::BuiltReviewText {
        use crate::review_structure::{ReviewTextBuilder, StructureKind, StructureUnit};
        let (section, (count, gap)) = self.target.initial();
        let (next_count, next_gap) = self.next;
        let location = format!("{section}구역 · {}쪽", self.target.page + 1);
        let (old_count, new_count) = (format!("동일 너비 {count}단"), format!("동일 너비 {next_count}단"));
        let (old_gap, new_gap) = (format!("간격 {} HWPUNIT", gap.0), format!("간격 {} HWPUNIT", next_gap.0));
        let mut text = ReviewTextBuilder::default();
        text.both(&location).both("\n");
        if old_count != new_count {
            text.unit(StructureUnit::replace(StructureKind::Section, &location, &old_count, &new_count));
        }
        text.sides(&old_count, &new_count).both(" · ");
        if old_gap != new_gap {
            text.unit(StructureUnit::replace(StructureKind::Section, &format!("{location} · 단"), &old_gap, &new_gap));
        }
        text.sides(&old_gap, &new_gap);
        text.finish()
    }
}

impl Preview {
    pub(crate) fn capture_agent_section_columns(&self, tab: Option<u64>) -> Result<SectionColumnsTarget, AgentEditError> {
        let at = self.agent_body_insert_position()?;
        let (version, caret) = at;
        let page = self.page().ok_or(AgentEditError::ChangedContext)?.index;
        if self.editor.caret_rect(version, caret).map_err(document_error)?.page_index != page {
            return Err(AgentEditError::ChangedContext);
        }
        verify_bound_source(&self.editor, version)?;
        Ok(SectionColumnsTarget {
            owner: self.story_view_owner(),
            tab: tab.ok_or(AgentEditError::ChangedContext)?,
            at, page, current: self.section_columns_at(at).map_err(document_error)?,
        })
    }

    pub(crate) fn review_agent_section_columns(
        &self, tab: Option<u64>, target: SectionColumnsTarget, next: (u8, PageLength),
    ) -> Result<SectionColumnsReview, AgentEditError> {
        let review = SectionColumnsReview { target, next };
        self.check_agent_section_columns(tab, &review)?;
        let (version, at) = review.target.at;
        let section = at.paragraph.section;
        let format = self.preferred_format();
        let bytes = self.editor.encode_document(version, format).map_err(|_| AgentEditError::PreflightSave)?;
        let mut copy = jueony_editor_native::open();
        let copied = copy.open_document(&bytes).map_err(|_| AgentEditError::PreflightReadback)?;
        if copy.section_columns(copied, section) != Ok(review.target.current) {
            return Err(AgentEditError::PreflightReadback);
        }
        let changed = copy.set_section_columns(copied, section, next.0, next.1).map_err(document_error)?;
        let bytes = copy.encode_document(changed, format).map_err(|_| AgentEditError::PreflightSave)?;
        let reopened = copy.open_document(&bytes).map_err(|_| AgentEditError::PreflightReadback)?;
        if copy.section_columns(reopened, section) != Ok(next) {
            return Err(AgentEditError::PreflightReadback);
        }
        Ok(review)
    }

    pub(crate) fn check_agent_section_columns(
        &self, tab: Option<u64>, review: &SectionColumnsReview,
    ) -> Result<(), AgentEditError> {
        let target = &review.target;
        let (version, caret) = target.at;
        if tab != Some(target.tab) || !Arc::ptr_eq(&self.story_view_owner(), &target.owner)
            || self.agent_body_insert_position()? != target.at
            || self.page().map(|page| page.index) != Some(target.page)
            || self.editor.caret_rect(version, caret).map_err(document_error)?.page_index != target.page
            || self.section_columns_at(target.at).map_err(document_error)? != target.current
        {
            return Err(AgentEditError::ChangedContext);
        }
        if review.next == target.current {
            return Err(AgentEditError::InvalidReplacement);
        }
        verify_bound_source(&self.editor, version)
    }

    pub(crate) fn apply_agent_section_columns(
        &mut self, tab: Option<u64>, review: SectionColumnsReview,
    ) -> Result<bool, AgentEditError> {
        self.check_agent_section_columns(tab, &review)?;
        self.set_captured_section_columns(review.target.at, review.next.0, review.next.1)
            .map_err(document_error)?;
        Ok(self.document_version() != review.target.at.0)
    }
}
