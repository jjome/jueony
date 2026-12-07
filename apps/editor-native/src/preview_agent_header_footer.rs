use std::sync::Arc;

use jueony_editor_native::{DocumentError, DocumentVersion, HeaderFooterKind, HeaderFooterPages, ParagraphAlignment, TextPosition};

use crate::document_tabs::DocumentTabId;
use super::{HeaderFooterSelection, Preview};

pub(crate) struct HeaderFooterTextReview {
    tab: DocumentTabId,
    target: HeaderFooterSelection,
    replacement: String,
}

pub(crate) struct ApprovedHeaderFooterText(HeaderFooterTextReview);

pub(crate) struct HeaderFooterCreationReview {
    owner: Arc<()>,
    tab: DocumentTabId,
    version: DocumentVersion,
    caret: TextPosition,
    page: u32,
    kind: HeaderFooterKind,
    provider: Option<StoryProviderScope>,
    used_scoped_writer: bool,
}

struct StoryProviderScope {
    file: jueony_editor_native::view_preferences::VerifiedViewSource,
    workspace: crate::window::window_agent_review::RepeatedRowWorkspace,
}

pub(crate) struct ApprovedHeaderFooterCreation(HeaderFooterCreationReview);

pub(crate) struct HeaderFooterDeletionReview {
    tab: DocumentTabId,
    target: HeaderFooterSelection,
    provider: Option<StoryProviderScope>,
}

pub(crate) struct ApprovedHeaderFooterDeletion(HeaderFooterDeletionReview);

impl HeaderFooterDeletionReview {
    pub(crate) fn workspace(&self) -> Option<&crate::window::window_agent_review::RepeatedRowWorkspace> {
        self.provider.as_ref().map(|scope| &scope.workspace)
    }

    pub(crate) fn respond(self, confirmed: bool) -> Option<ApprovedHeaderFooterDeletion> {
        confirmed.then_some(ApprovedHeaderFooterDeletion(self))
    }
}

impl Preview {
    pub(crate) fn prepare_header_footer_deletion(
        &self, tab: DocumentTabId, kind: HeaderFooterKind,
    ) -> Result<(HeaderFooterDeletionReview, crate::agent_review::AgentReviewText), DocumentError> {
        let target = self.header_footer_for_deletion(kind)?.ok_or(DocumentError::Unsupported)?;
        self.check_header_footer_deletion_context(&target)?;
        // The target found for `kind` carries that kind, which names it in the text.
        let review = HeaderFooterDeletionReview { tab, target, provider: None };
        let text = review.structured();
        let comparison = crate::agent_review::AgentReviewText { before: text.before, after: text.after, changed: 1 };
        Ok((review, comparison))
    }

    pub(crate) fn prepare_provider_header_footer_deletion(
        &self, tab: DocumentTabId, kind: HeaderFooterKind,
        workspace: crate::window::window_agent_review::RepeatedRowWorkspace,
    ) -> Result<(HeaderFooterDeletionReview, crate::agent_review::AgentReviewText), crate::agent_review::AgentEditError> {
        use crate::agent_review::{AgentEditError, document_error, preflight_document, verify_copy};
        let (mut review, comparison) = self.prepare_header_footer_deletion(tab, kind).map_err(document_error)?;
        let file = self.editor.verified_view_source(review.target.version).map_err(|_| AgentEditError::SourceChanged)?;
        review.provider = Some(StoryProviderScope { file, workspace });
        self.check_header_footer_deletion(Some(tab), &review).map_err(document_error)?;
        let address = review.target.address;
        let page = review.target.page;
        let original = review.target.original.as_str();
        preflight_document(&self.editor, review.target.version, self.preferred_format(),
            |copy, version| {
                if copy.direct_page_header_footer(version, page, kind).map_err(document_error)? != Some(address)
                    || copy.header_footer_text(version, address).map_err(document_error)? != original
                {
                    return Err(AgentEditError::PreflightReadback);
                }
                copy.delete_header_footer(version, address).map_err(document_error)
            },
            |copy, version, path| copy.save_new_file(version, path).map(|_| ()).map_err(|_| AgentEditError::PreflightSave),
            verify_copy,
        )?;
        self.check_header_footer_deletion(Some(tab), &review).map_err(document_error)?;
        Ok((review, comparison))
    }

    fn check_header_footer_deletion_context(&self, target: &HeaderFooterSelection) -> Result<(), DocumentError> {
        let (version, caret) = self.agent_body_insert_position().map_err(|_| DocumentError::InvalidRange)?;
        if (version, caret, caret.paragraph.section) != (target.version, target.caret, target.address.anchor.section) {
            return Err(DocumentError::StaleVersion);
        }
        // The visible direct declaration identifies the physical page even when
        // its control makes caret geometry unavailable in the owner paragraph.
        self.verify_header_footer_selection(target, true)
    }

    pub(crate) fn check_header_footer_deletion(
        &self, tab: Option<DocumentTabId>, review: &HeaderFooterDeletionReview,
    ) -> Result<(), DocumentError> {
        if tab != Some(review.tab) {
            return Err(DocumentError::StaleVersion);
        }
        self.check_header_footer_deletion_context(&review.target)?;
        if let Some(scope) = &review.provider {
            self.check_story_provider_source(review.target.version, scope)?;
            let address = review.target.address;
            let declared = self.editor.header_footers(review.target.version, address.anchor.section)?;
            if !declared.iter().filter(|owner| owner.kind == address.kind).copied().eq([address]) {
                return Err(DocumentError::Unsupported);
            }
        }
        Ok(())
    }

    pub(crate) fn apply_header_footer_deletion(
        &mut self, tab: Option<DocumentTabId>, approved: ApprovedHeaderFooterDeletion,
    ) -> Result<(), DocumentError> {
        let ApprovedHeaderFooterDeletion(review) = approved;
        self.check_header_footer_deletion(tab, &review)?;
        self.delete_header_footer(review.target)
    }
}

impl HeaderFooterCreationReview {
    pub(crate) fn workspace(&self) -> Option<&crate::window::window_agent_review::RepeatedRowWorkspace> {
        self.provider.as_ref().map(|scope| &scope.workspace)
    }

    pub(crate) fn respond(self, confirmed: bool) -> Option<ApprovedHeaderFooterCreation> {
        confirmed.then_some(ApprovedHeaderFooterCreation(self))
    }

    pub(crate) fn comparison(&self) -> crate::agent_review::AgentReviewText {
        let text = self.structured();
        crate::agent_review::AgentReviewText { before: text.before, after: text.after, changed: 1 }
    }
}

impl Preview {
    pub(crate) fn prepare_header_footer_creation(
        &self, tab: DocumentTabId, kind: HeaderFooterKind,
    ) -> Result<HeaderFooterCreationReview, DocumentError> {
        let (version, caret) = self.agent_body_insert_position().map_err(|_| DocumentError::InvalidRange)?;
        let page = self.page().ok_or(DocumentError::InvalidPageRange)?.index;
        if self.editor.caret_rect(version, caret)?.page_index != page {
            return Err(DocumentError::InvalidPageRange);
        }
        let section = caret.paragraph.section;
        if self.editor.header_footers(version, section)?.iter().any(|address| address.kind == kind) {
            return Err(DocumentError::HeaderFooterAlreadyDeclared);
        }
        // An all-pages declaration could also shadow a previous odd/even story.
        for previous in 0..section {
            if self.editor.header_footers(version, previous)?.iter().any(|address| address.kind == kind) {
                return Err(DocumentError::Unsupported);
            }
        }
        // Do not introduce a new inherited owner in a subsequent section.
        match self.editor.header_footers(version, section + 1) {
            Err(DocumentError::InvalidRange) => {}
            Ok(next) if next.iter().any(|address| address.kind == kind && address.pages == HeaderFooterPages::All) => {}
            Ok(_) => return Err(DocumentError::Unsupported),
            Err(error) => return Err(error),
        }
        Ok(HeaderFooterCreationReview { owner: self.story_view_owner(), tab, version, caret, page, kind, provider: None, used_scoped_writer: false })
    }

    pub(crate) fn prepare_provider_header_footer_creation(
        &self, tab: DocumentTabId, kind: HeaderFooterKind,
        workspace: crate::window::window_agent_review::RepeatedRowWorkspace,
    ) -> Result<HeaderFooterCreationReview, crate::agent_review::AgentEditError> {
        use crate::agent_review::{AgentEditError, document_error, preflight_document, verify_copy};
        let mut review = self.prepare_header_footer_creation(tab, kind).map_err(document_error)?;
        let file = self.editor.verified_view_source(review.version).map_err(|_| AgentEditError::SourceChanged)?;
        review.provider = Some(StoryProviderScope { file, workspace });
        self.check_header_footer_creation(Some(tab), &review).map_err(document_error)?;
        let mut used_scoped_writer = false;
        let section = review.caret.paragraph.section;
        let preflight_format = self.preferred_format();
        preflight_document(&self.editor, review.version, preflight_format,
            |copy, version| copy.create_header_footer(version, section, kind, HeaderFooterPages::All)
                .map(|receipt| receipt.version).map_err(document_error),
            |copy, version, path| {
                if preflight_format == jueony_editor_native::DocumentFormat::Hwpx && !self.has_unsaved_changes() {
                    let source = &review.provider.as_ref().expect("provider review has source").file;
                    used_scoped_writer = self.editor.save_blank_story_review_copy(
                        review.version, source, section, kind, path.clone(),
                    ).map_err(|error| match error {
                        jueony_editor_native::FileError::NotFound | jueony_editor_native::FileError::ExternalChange
                            => AgentEditError::SourceChanged,
                        _ => AgentEditError::PreflightSave,
                    })?;
                    if used_scoped_writer { return Ok(()); }
                }
                copy.save_new_file(version, path).map(|_| ()).map_err(|_| AgentEditError::PreflightSave)
            },
            verify_copy,
        )?;
        review.used_scoped_writer = used_scoped_writer;
        self.check_header_footer_creation(Some(tab), &review).map_err(document_error)?;
        Ok(review)
    }

    pub(crate) fn check_header_footer_creation(
        &self, tab: Option<DocumentTabId>, review: &HeaderFooterCreationReview,
    ) -> Result<(), DocumentError> {
        if tab != Some(review.tab) || !Arc::ptr_eq(&review.owner, &self.story_view_owner()) {
            return Err(DocumentError::StaleVersion);
        }
        let (version, caret) = self.agent_body_insert_position().map_err(|_| DocumentError::StaleVersion)?;
        if (version, caret, self.page().map(|page| page.index)) != (review.version, review.caret, Some(review.page)) {
            return Err(DocumentError::StaleVersion);
        }
        if let Some(scope) = &review.provider {
            self.check_story_provider_source(version, scope)?;
        }
        self.prepare_header_footer_creation(review.tab, review.kind)?;
        Ok(())
    }

    fn check_story_provider_source(&self, version: DocumentVersion, scope: &StoryProviderScope) -> Result<(), DocumentError> {
        if self.editor.verified_view_source(version).ok().as_ref() != Some(&scope.file) {
            return Err(DocumentError::StaleVersion);
        }
        if std::fs::metadata(&scope.file.path).map_or(true, |info| info.permissions().readonly()) {
            return Err(DocumentError::ProtectedDocument);
        }
        Ok(())
    }

    pub(crate) fn apply_header_footer_creation(
        &mut self, tab: Option<DocumentTabId>, approved: ApprovedHeaderFooterCreation,
    ) -> Result<(), DocumentError> {
        let ApprovedHeaderFooterCreation(review) = approved;
        let _source_guard = if review.used_scoped_writer {
            Some(self.editor.hold_verified_source(review.version).map_err(|_| DocumentError::StaleVersion)?)
        } else {
            None
        };
        self.check_header_footer_creation(tab, &review)?;
        self.create_header_footer((review.version, review.caret.paragraph.section), review.kind, HeaderFooterPages::All, jueony_editor_native::HeaderFooterTemplate::Empty)
    }
}

impl HeaderFooterSelection {
    pub(crate) fn original_text(&self) -> &str {
        &self.original
    }
}

impl HeaderFooterTextReview {
    pub(crate) fn scope(&self) -> (usize, HeaderFooterKind) {
        (self.target.address.anchor.section, self.target.address.kind)
    }

    pub(crate) fn comparison(&self) -> (&str, &str) {
        (&self.target.original, &self.replacement)
    }

    pub(crate) fn respond(self, accepted: bool) -> Option<ApprovedHeaderFooterText> {
        accepted.then_some(ApprovedHeaderFooterText(self))
    }
}

impl Preview {
    #[cfg(test)]
    pub(crate) fn review_header_footer_text(
        &self, tab: DocumentTabId, kind: HeaderFooterKind, replacement: String,
    ) -> Result<HeaderFooterTextReview, DocumentError> {
        let target = self.capture_header_footer_text_target(kind)?;
        self.prepare_header_footer_text_review(tab, target, replacement)
    }

    pub(crate) fn capture_header_footer_text_target(&self, kind: HeaderFooterKind) -> Result<HeaderFooterSelection, DocumentError> {
        let target = self.basic_header_footer_review_target(kind)?;
        self.editor.header_footer_bold(target.version, target.address)?;
        Ok(target)
    }

    pub(crate) fn prepare_header_footer_text_review(
        &self, tab: DocumentTabId, target: HeaderFooterSelection, replacement: String,
    ) -> Result<HeaderFooterTextReview, DocumentError> {
        self.verify_header_footer_selection(&target, true)?;
        if replacement == target.original || replacement.trim().is_empty()
            || replacement.chars().count() > 4000
            || replacement.chars().any(|ch| ch.is_control() || matches!(ch, '\u{2028}' | '\u{2029}'))
        {
            return Err(DocumentError::InvalidRange);
        }
        Ok(HeaderFooterTextReview { tab, target, replacement })
    }

    pub(crate) fn check_header_footer_text_review(
        &self, active_tab: Option<DocumentTabId>, review: &HeaderFooterTextReview,
    ) -> Result<(), DocumentError> {
        if active_tab != Some(review.tab) {
            return Err(DocumentError::StaleVersion);
        }
        self.verify_header_footer_selection(&review.target, true)
    }

    pub(crate) fn apply_header_footer_text_review(
        &mut self, active_tab: Option<DocumentTabId>, approved: ApprovedHeaderFooterText,
    ) -> Result<bool, DocumentError> {
        let ApprovedHeaderFooterText(review) = approved;
        self.check_header_footer_text_review(active_tab, &review)?;
        let HeaderFooterTextReview { target, replacement, .. } = review;
        // A file replacement can leave the open document's version and story unchanged.
        crate::agent_review::verify_bound_source(&self.editor, target.version)
            .map_err(|_| DocumentError::StaleVersion)?;
        let (bytes, replacement) = super::story_difference(&target.original, &replacement);
        let updated = self.editor.replace_single_line_header_footer_text(jueony_editor_native::ReplaceHeaderFooterText {
            version: target.version, address: target.address, bytes, replacement,
        })?;
        self.refresh_story_page(updated);
        Ok(updated != target.version)
    }
}

pub(crate) struct HeaderFooterAlignmentReview {
    target: HeaderFooterSelection,
    before: ParagraphAlignment,
}

pub(crate) struct ApprovedHeaderFooterAlignment(HeaderFooterAlignmentReview);

pub(crate) struct HeaderFooterBoldReview {
    tab: DocumentTabId,
    target: HeaderFooterSelection,
}

pub(crate) struct ApprovedHeaderFooterBold(HeaderFooterBoldReview);

impl HeaderFooterBoldReview {
    pub(crate) fn scope(&self) -> (usize, HeaderFooterKind) {
        (self.target.address.anchor.section, self.target.address.kind)
    }

    pub(crate) fn comparison(&self) -> (bool, bool) {
        (false, true)
    }

    pub(crate) fn respond(self, accepted: bool) -> Option<ApprovedHeaderFooterBold> {
        accepted.then_some(ApprovedHeaderFooterBold(self))
    }
}

impl HeaderFooterAlignmentReview {
    pub(crate) fn scope(&self) -> (usize, HeaderFooterKind) {
        (self.target.address.anchor.section, self.target.address.kind)
    }

    pub(crate) fn comparison(&self) -> (ParagraphAlignment, ParagraphAlignment) {
        (self.before, ParagraphAlignment::Center)
    }

    pub(crate) fn respond(self, accepted: bool) -> Option<ApprovedHeaderFooterAlignment> {
        accepted.then_some(ApprovedHeaderFooterAlignment(self))
    }
}

impl Preview {
    pub(crate) fn review_header_footer_alignment(
        &self, kind: HeaderFooterKind,
    ) -> Result<HeaderFooterAlignmentReview, DocumentError> {
        let target = self.basic_header_footer_review_target(kind)?;
        let before = self.editor.header_footer_alignment(target.version, target.address)?;
        if before == ParagraphAlignment::Center {
            return Err(DocumentError::InvalidRange);
        }
        Ok(HeaderFooterAlignmentReview { target, before })
    }

    pub(crate) fn check_header_footer_alignment_review(
        &self, review: &HeaderFooterAlignmentReview,
    ) -> Result<(), DocumentError> {
        self.verify_header_footer_selection(&review.target, true)?;
        if self.editor.header_footer_alignment(review.target.version, review.target.address)? != review.before {
            return Err(DocumentError::StaleVersion);
        }
        Ok(())
    }

    pub(crate) fn apply_header_footer_alignment_review(
        &mut self, approved: ApprovedHeaderFooterAlignment,
    ) -> Result<bool, DocumentError> {
        let review = approved.0;
        self.check_header_footer_alignment_review(&review)?;
        self.center_header_footer(review.target)
    }

    fn basic_header_footer_review_target(&self, kind: HeaderFooterKind) -> Result<HeaderFooterSelection, DocumentError> {
        let target = self.header_footer_selection(kind, true)?.ok_or(DocumentError::Unsupported)?;
        if target.address.pages != HeaderFooterPages::All || target.original.is_empty() {
            return Err(DocumentError::Unsupported);
        }
        Ok(target)
    }

        pub(crate) fn review_header_footer_bold(
        &self, tab: DocumentTabId, kind: HeaderFooterKind,
    ) -> Result<HeaderFooterBoldReview, DocumentError> {
        let target = self.basic_header_footer_review_target(kind)?;
        if self.editor.header_footer_bold(target.version, target.address)? {
            return Err(DocumentError::InvalidRange);
        }
        Ok(HeaderFooterBoldReview { tab, target })
    }

        pub(crate) fn check_header_footer_bold_review(
        &self, active_tab: Option<DocumentTabId>, review: &HeaderFooterBoldReview,
    ) -> Result<(), DocumentError> {
        let HeaderFooterBoldReview { tab, target } = review;
        if active_tab != Some(*tab) {
            return Err(DocumentError::StaleVersion);
        }
        self.verify_header_footer_selection(target, true)?;
        if self.editor.header_footer_bold(target.version, target.address)? {
            return Err(DocumentError::StaleVersion);
        }
        Ok(())
    }

    pub(crate) fn apply_header_footer_bold_review(
        &mut self, active_tab: Option<DocumentTabId>, approved: ApprovedHeaderFooterBold,
    ) -> Result<bool, DocumentError> {
        let ApprovedHeaderFooterBold(review) = approved;
        self.check_header_footer_bold_review(active_tab, &review)?;
        self.bold_header_footer(review.target)
    }
}

/// Typed units of the header and footer approvals, for the approval window's structure list.
mod structure_units {
    use super::*;
    use crate::agent_review::AgentReviewText;
    use crate::review_structure::{BuiltReviewText, ReviewTextBuilder, StructureKind, StructureUnit};

    fn kind_label(kind: HeaderFooterKind) -> &'static str {
        match kind { HeaderFooterKind::Header => "머리말", HeaderFooterKind::Footer => "꼬리말" }
    }

    /// The address the approval text gives a direct header or footer of all pages.
    fn all_pages(target: &HeaderFooterSelection) -> String {
        format!("구역 {} · 전체 쪽 {}", target.address.anchor.section + 1, kind_label(target.address.kind))
    }

    fn text(built: BuiltReviewText) -> AgentReviewText {
        AgentReviewText { before: built.before, after: built.after, changed: 1 }
    }

    impl HeaderFooterTextReview {
        /// The approval text, written with its structure unit.
        pub(crate) fn review_text(&self) -> AgentReviewText {
            text(self.structured())
        }

        pub(crate) fn structure_units(&self) -> Vec<StructureUnit> {
            self.structured().units
        }

        fn structured(&self) -> BuiltReviewText {
            let location = all_pages(&self.target);
            let (before, after) = (self.target.original.as_str(), self.replacement.as_str());
            let unit = match (before.is_empty(), after.is_empty()) {
                (true, false) => StructureUnit::insert(StructureKind::HeaderFooter, &location, after),
                (false, true) => StructureUnit::delete(StructureKind::HeaderFooter, &location, before),
                _ => StructureUnit::replace(StructureKind::HeaderFooter, &location, before, after),
            };
            let mut built = ReviewTextBuilder::default();
            built.unit(unit).both(&location).both("\n").sides(before, after);
            built.finish()
        }
    }

    impl HeaderFooterBoldReview {
        /// The approval text, written with its structure unit.
        pub(crate) fn review_text(&self) -> AgentReviewText {
            text(self.structured())
        }

        pub(crate) fn structure_units(&self) -> Vec<StructureUnit> {
            self.structured().units
        }

        fn structured(&self) -> BuiltReviewText {
            let location = all_pages(&self.target);
            let label = |bold| if bold { "굵게" } else { "보통" };
            let (before, after) = self.comparison();
            let mut built = ReviewTextBuilder::default();
            built.unit(StructureUnit::replace(StructureKind::HeaderFooter, &location, label(before), label(after)))
                .both(&location).both(" · ").sides(label(before), label(after));
            built.finish()
        }
    }

    impl HeaderFooterAlignmentReview {
        /// The approval text, written with its structure unit.
        pub(crate) fn review_text(&self) -> AgentReviewText {
            text(self.structured())
        }

        pub(crate) fn structure_units(&self) -> Vec<StructureUnit> {
            self.structured().units
        }

        fn structured(&self) -> BuiltReviewText {
            let location = all_pages(&self.target);
            let label = |alignment| format!("{} 정렬", crate::comparison_text::alignment_label(alignment));
            let (before, after) = self.comparison();
            let (before, after) = (label(before), label(after));
            let mut built = ReviewTextBuilder::default();
            built.unit(StructureUnit::replace(StructureKind::HeaderFooter, &location, &before, &after))
                .both(&location).both(" · ").sides(&before, &after);
            built.finish()
        }
    }

    impl HeaderFooterCreationReview {
        pub(crate) fn structure_units(&self) -> Vec<StructureUnit> {
            self.structured().units
        }

        /// The approval text of a new empty declaration and its unit.
        pub(super) fn structured(&self) -> BuiltReviewText {
            let (section, kind) = (self.caret.paragraph.section + 1, kind_label(self.kind));
            let declared = format!("{section}구역의 전체 쪽에 빈 {kind} 선언");
            let mut built = ReviewTextBuilder::default();
            built.unit(StructureUnit::insert(StructureKind::HeaderFooter, &format!("{section}구역 {kind}"), &declared))
                .sides(&format!("{section}구역에 {kind} 없음"), &declared);
            built.finish()
        }
    }

    impl HeaderFooterDeletionReview {
        pub(crate) fn structure_units(&self) -> Vec<StructureUnit> {
            self.structured().units
        }

        /// The approval text of removing a direct declaration and its unit.
        pub(super) fn structured(&self) -> BuiltReviewText {
            let target = &self.target;
            let pages = match target.address.pages {
                HeaderFooterPages::All => "모든 쪽",
                HeaderFooterPages::Odd => "홀수 쪽",
                HeaderFooterPages::Even => "짝수 쪽",
            };
            let location = format!("{}구역 · {pages} {} · 현재 {}쪽", target.address.anchor.section + 1,
                kind_label(target.address.kind), u64::from(target.page) + 1);
            let original = if target.original.is_empty() { "(빈 내용)" } else { target.original.as_str() };
            let mut built = ReviewTextBuilder::default();
            built.unit(StructureUnit::delete(StructureKind::HeaderFooter, &location, original))
                .both(&location)
                .sides(&format!("\r\n{original}"),
                    " 직접 선언 삭제\r\n이 선언을 이어받는 쪽의 표시도 바뀔 수 있습니다. 이전 구역의 정의가 표시될 수 있습니다.");
            built.finish()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::page::PageDirection;
    use jueony_editor_native::{DocumentPage, PageTextRun, open};
    use rhwp_wrap::{BodyParagraph, DocumentEdit, DocumentFormat, NewDocument, TextPosition, TextRange};

    fn run(page: &DocumentPage, text: &str) -> PageTextRun {
        page.text.iter().find(|run| run.text == text).unwrap_or_else(|| panic!("missing {text} on page {}: {:?}", page.index, page.text)).clone()
    }

    fn two_section_story_fixture() -> rhwp_wrap::Document {
        let mut seed = rhwp_wrap::new_document(NewDocument::default()).unwrap();
        let start = BodyParagraph { section: 0, paragraph: 0 };
        seed.apply(DocumentEdit::ReplaceText {
            range: TextRange { paragraph: start, bytes: 0..0 }, replacement: "FirstSecondThird",
        }).unwrap();
        seed.insert_page_break(TextPosition { paragraph: start, byte: "First".len() }).unwrap();
        seed.insert_section_break(TextPosition {
            paragraph: BodyParagraph { section: 0, paragraph: 1 }, byte: "Second".len(),
        }).unwrap();
        for (section, kind, text) in [
            (0, rhwp_wrap::HeaderFooterKind::Header, "Header target"),
            (0, rhwp_wrap::HeaderFooterKind::Footer, "Footer target"),
            (1, rhwp_wrap::HeaderFooterKind::Header, "Other section"),
            (1, rhwp_wrap::HeaderFooterKind::Footer, "Other footer"),
        ] {
            let address = seed.create_header_footer(section, kind, rhwp_wrap::HeaderFooterPages::All).unwrap();
            seed.replace_header_footer_text(address, 0..0, text).unwrap();
        }
        seed
    }

    #[test]
    fn a021_local_story_creation_requires_current_confirmed_review() {
        use std::cell::RefCell;
        use crate::{agent_edit_controller::{ReviewApplication, ReviewDecision}, model_session::ModelSession};
        use jueony_editor_native::{
            document_history::WorkspaceHistory,
            workspaces::{FolderRelativePath, WorkspaceChange, WorkspaceCommand, WorkspaceMutations, WorkspaceStore},
        };

        let mut seed = rhwp_wrap::new_document(NewDocument::default()).unwrap();
        let start = BodyParagraph { section: 0, paragraph: 0 };
        seed.apply(DocumentEdit::ReplaceText {
            range: TextRange { paragraph: start, bytes: 0..0 }, replacement: "FirstSecond",
        }).unwrap();
        seed.insert_section_break(TextPosition { paragraph: start, byte: 5 }).unwrap();
        let scratch = tempfile::tempdir().unwrap();
        let root = scratch.path().join("work");
        std::fs::create_dir(&root).unwrap();
        let mut store = WorkspaceStore::open(scratch.path()).unwrap();
        let WorkspaceChange::WorkspaceCreated(workspace) =
            store.apply(WorkspaceCommand::CreateWorkspace { name: "A" }).unwrap() else { panic!() };
        store.set_work_root(workspace, Some(&root)).unwrap();
        let tab = DocumentTabId::new(1).unwrap();
        let at = jueony_editor_native::TextPosition {
            paragraph: jueony_editor_native::Paragraph { section: 1, index: 0 }, byte: 0,
        };
        for (format, ext) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
            let bytes = seed.encode(format).unwrap();
            for kind in [HeaderFooterKind::Header, HeaderFooterKind::Footer] {
                let filename = format!("input-{kind:?}.{ext}");
                let path = root.join(&filename);
                std::fs::write(&path, &bytes).unwrap();
                let view = RefCell::new(Preview::new().unwrap());
                view.borrow_mut().open_file(path.clone()).unwrap();
                assert!(matches!(view.borrow().prepare_header_footer_creation(tab, kind), Err(DocumentError::Unsupported)));
                assert!(view.borrow_mut().browse_page(PageDirection::Next).unwrap());
                view.borrow_mut().return_from_story(at);
                let version = view.borrow().version;
                view.borrow_mut().editor.bind_workspace_edit_policy(version, Some(scratch.path().to_owned()), path.clone());
                let session = ModelSession::default();
                let stage = || session.prepare_header_footer_creation(&view.borrow(), tab, kind).unwrap().0;
                let apply = |id, active| session.apply_document_review(
                    id, &view, Some(active), || false, || unreachable!(), || Ok(Some(scratch.path().to_owned())),
                );
                let cancelled = stage();
                assert!(matches!(apply(cancelled, 1), ReviewApplication::Ignored));
                assert!(matches!(session.resolve_document_review(cancelled, Ok(false)), ReviewDecision::Notice(_)));
                let wrong_tab = stage();
                assert!(matches!(session.resolve_document_review(wrong_tab, Ok(true)), ReviewDecision::Queue));
                assert!(matches!(apply(wrong_tab, 2), ReviewApplication::Notice(_)));
                let moved = stage();
                assert!(matches!(session.resolve_document_review(moved, Ok(true)), ReviewDecision::Queue));
                assert!(view.borrow_mut().browse_page(PageDirection::Previous).unwrap());
                assert!(matches!(apply(moved, 1), ReviewApplication::Notice(_)));
                assert!(view.borrow_mut().browse_page(PageDirection::Next).unwrap());
                let locked = stage();
                assert!(matches!(session.resolve_document_review(locked, Ok(true)), ReviewDecision::Queue));
                let work_root = store.state().workspace(workspace).unwrap().work_root().unwrap();
                let policy = WorkspaceMutations::for_workspace(work_root, scratch.path(), workspace).unwrap();
                let relative = FolderRelativePath::parse(std::path::Path::new(&filename)).unwrap();
                policy.protect_file(&relative, true).unwrap();
                assert!(matches!(apply(locked, 1), ReviewApplication::Notice(_)));
                policy.protect_file(&relative, false).unwrap();
                assert_eq!(view.borrow_mut().editor.undo(version), Err(DocumentError::HistoryUnavailable));
                assert_eq!(view.borrow().editor.workspace_history_document_id(version, &mut store, workspace).unwrap(), None);
                let stale = view.borrow().prepare_header_footer_creation(tab, kind).unwrap().respond(true).unwrap();
                let accepted = stage();
                assert!(matches!(session.resolve_document_review(accepted, Ok(true)), ReviewDecision::Queue));
                assert!(matches!(apply(accepted, 1), ReviewApplication::Changed));
                assert!(matches!(apply(accepted, 1), ReviewApplication::Ignored));
                let mut view = view.borrow_mut();
                let edited = view.version;
                assert_eq!(edited.revision, version.revision + 1);
                assert_eq!(view.body_insertion(), Ok((edited, at)));
                assert_eq!(view.apply_header_footer_creation(Some(tab), stale), Err(DocumentError::StaleVersion));
                let page = view.page().unwrap().index;
                assert_eq!(page, 1);
                let declared = view.editor.direct_page_header_footer(edited, page, kind).unwrap().unwrap();
                assert_eq!((declared.anchor.section, declared.kind, declared.pages), (1, kind, HeaderFooterPages::All));
                assert_eq!(view.editor.header_footers(edited, 1).unwrap(), [declared]);
                assert_eq!(view.editor.header_footer_text(edited, declared), Ok(""));
                // At this location an empty story can make caret geometry unsupported.
                // The Agent must fail closed before reaching the duplicate check in that case.
                let expected = match view.editor.caret_rect(edited, at) {
                    Ok(rect) if rect.page_index == page => DocumentError::HeaderFooterAlreadyDeclared,
                    Err(DocumentError::Unsupported) => DocumentError::Unsupported,
                    other => panic!("{ext}/{kind:?}: unexpected post-creation caret geometry {other:?}"),
                };
                assert_eq!(view.prepare_header_footer_creation(tab, kind).err(), Some(expected));
                assert_eq!(view.editor.create_header_footer(edited, 1, kind, HeaderFooterPages::All),
                    Err(DocumentError::HeaderFooterAlreadyDeclared));
                assert!(view.editor.header_footers(edited, 0).unwrap().is_empty());
                let id = view.editor.workspace_history_document_id(edited, &mut store, workspace).unwrap().unwrap();
                let history = WorkspaceHistory::open(&mut store, workspace).unwrap();
                let versions = history.versions(&id, view.preferred_format()).unwrap();
                let [event] = versions.as_slice() else { panic!("expected one approved event") };
                let before = history.read_before_version(&id, view.preferred_format(), &event.id).unwrap().unwrap();
                let after = history.read_version(&id, view.preferred_format(), &event.id).unwrap().unwrap();
                let mut archived = open();
                let previous = archived.open_document(&before).unwrap();
                let current = archived.open_document(&after).unwrap();
                assert!(archived.header_footers(previous, 1).unwrap().is_empty());
                assert_eq!(archived.direct_page_header_footer(current, 1, kind).unwrap(), Some(declared));
                let output = scratch.path().join(format!("copy-{kind:?}.{ext}"));
                view.save_new_file(output.clone()).unwrap();
                let mut reader = open();
                let saved = reader.open_file(output).unwrap();
                assert!(reader.header_footers(saved, 0).unwrap().is_empty());
                let address = reader.direct_page_header_footer(saved, 1, kind).unwrap().unwrap();
                assert_eq!((address.anchor.section, address.pages), (1, HeaderFooterPages::All));
                assert_eq!(reader.header_footer_text(saved, address), Ok(""));
                let undone = view.editor.undo(edited).unwrap();
                assert!(view.editor.header_footers(undone, 1).unwrap().is_empty());
                assert_eq!(view.editor.undo(undone), Err(DocumentError::HistoryUnavailable));
                assert_eq!(std::fs::read(path.clone()).unwrap(), bytes);
            }

            let mut source = open();
            let seeded = source.open_document(include_bytes!("../tests/fixtures/inherited-story.hwpx")).unwrap();
            let inherited_path = scratch.path().join(format!("inherited.{ext}"));
            let inherited_format = match format {
                DocumentFormat::Hwp => jueony_editor_native::DocumentFormat::Hwp,
                DocumentFormat::Hwpx => jueony_editor_native::DocumentFormat::Hwpx,
            };
            std::fs::write(&inherited_path, source.encode_document(seeded, inherited_format).unwrap()).unwrap();
            let mut view = Preview::new().unwrap();
            view.open_file(inherited_path).unwrap();
            let kind = HeaderFooterKind::Header;
            let first = view.editor.direct_page_header_footer(view.version, 0, kind).unwrap().unwrap();
            assert_eq!(first.anchor.section, 0);
            let text = view.editor.header_footer_text(view.version, first).unwrap();
            assert!(!text.is_empty());
            assert_eq!(view.editor.direct_page_header_footer(view.version, 1, kind), Ok(None));
            assert!(view.browse_page(PageDirection::Next).unwrap());
            view.return_from_story(at);
            assert_eq!(view.editor.caret_rect(view.version, at).unwrap().page_index, 1);
            let (version, inherited, text) = view.header_footer_for_edit(kind).unwrap().unwrap();
            assert_eq!((version, inherited), (view.version, first));
            assert_eq!(view.editor.header_footer_text(version, first), Ok(text.as_str()));
            assert!(matches!(view.prepare_header_footer_creation(tab, kind), Err(DocumentError::Unsupported)));
            assert!(view.editor.header_footers(view.version, 1).unwrap().is_empty());
        }
    }

    #[test]
    fn nr14_equal_story_text_does_not_authorize_another_section() {
        let mut seed = two_section_story_fixture();
        for address in seed.section_header_footers(1).unwrap() {
            let (original, shared) = match address.kind {
                rhwp_wrap::HeaderFooterKind::Header => ("Other section", "Header target"),
                rhwp_wrap::HeaderFooterKind::Footer => ("Other footer", "Footer target"),
            };
            seed.replace_header_footer_text(address, 0..original.len(), shared).unwrap();
        }
        let scratch = tempfile::tempdir().unwrap();
        let tab = DocumentTabId::new(1).unwrap();
        for (format, ext) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
            let bytes = seed.encode(format).unwrap();
            let path = scratch.path().join(format!("source.{ext}"));
            std::fs::write(&path, &bytes).unwrap();
            for kind in [HeaderFooterKind::Header, HeaderFooterKind::Footer] {
                let mut view = Preview::new().unwrap();
                view.open_file(path.clone()).unwrap();
                let (version, first, original) = view.header_footer_for_edit(kind).unwrap().unwrap();
                let stale = view.review_header_footer_text(tab, kind, "Stale".into()).unwrap().respond(true).unwrap();
                assert!(view.browse_page(PageDirection::Next).unwrap());
                assert!(view.browse_page(PageDirection::Next).unwrap());
                let (_, second, same_text) = view.header_footer_for_edit(kind).unwrap().unwrap();
                assert_eq!(same_text, original);
                assert_eq!((first.anchor.section, second.anchor.section), (0, 1));
                let body = jueony_editor_native::TextPosition {
                    paragraph: jueony_editor_native::Paragraph { section: 1, index: 0 }, byte: 0,
                };
                view.return_from_story(body);
                assert_eq!(view.apply_header_footer_text(version, first, &original, "Stale"), Err(DocumentError::StaleVersion));
                assert_eq!(view.apply_header_footer_text_review(Some(tab), stale), Err(DocumentError::StaleVersion));
                assert_eq!(view.body_insertion(), Ok((version, body)));
                assert_eq!(view.editor.undo(version), Err(DocumentError::HistoryUnavailable));
                assert_eq!(view.apply_header_footer_text(version, second, &same_text, "New text"), Ok(true));
                assert_eq!(view.body_insertion(), Ok((view.version, body)));
                assert_eq!(view.page().unwrap().index, 2);
                let copy = scratch.path().join(format!("copy-{kind:?}.{ext}"));
                view.save_new_file(copy.clone()).unwrap();
                let mut reader = open();
                let saved = reader.open_file(copy).unwrap();
                assert_eq!(reader.page_header_footer(saved, 0, kind), Ok(Some(first)));
                assert_eq!(reader.page_header_footer(saved, 2, kind), Ok(Some(second)));
                assert_eq!(reader.header_footer_text(saved, first), Ok(original.as_str()));
                assert_eq!(reader.header_footer_text(saved, second), Ok("New text"));
                let undone = view.editor.undo(view.version).unwrap();
                assert_eq!(view.editor.header_footer_text(undone, second), Ok(original.as_str()));
                assert_eq!(view.editor.undo(undone), Err(DocumentError::HistoryUnavailable));
                assert_eq!(std::fs::read(&path).unwrap(), bytes);
                println!("{ext}/{kind:?}: stale owner rejected, body caret preserved, exact saved owner and one Undo");
            }
        }
    }

    #[test]
    fn a025_text_review_preserves_the_exact_story_and_undo_in_both_formats() {
        let mut seed = two_section_story_fixture();
        let footer = seed.section_header_footers(0).unwrap().into_iter()
            .find(|address| address.kind == rhwp_wrap::HeaderFooterKind::Footer).unwrap();
        assert_eq!(seed.bold_header_footer(footer), Ok(true));
        let scratch = tempfile::tempdir().unwrap();
        let tab = DocumentTabId::new(1).unwrap();
        let foreign_tab = DocumentTabId::new(2).unwrap();
        for (format, ext) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
            let bytes = seed.encode(format).unwrap();
            let path = scratch.path().join(format!("input.{ext}"));
            std::fs::write(&path, &bytes).unwrap();
            for (kind, original, other, sibling) in [
                (HeaderFooterKind::Header, "Header target", HeaderFooterKind::Footer, "Footer target"),
                (HeaderFooterKind::Footer, "Footer target", HeaderFooterKind::Header, "Header target"),
            ] {
                let mut view = Preview::new().unwrap();
                view.open_file(path.clone()).unwrap();
                let version = view.version;
                let baseline = view.editor.page_layout(version, 0..3).unwrap().pages;
                let replacement = "새 한글 문구";
                let capture = |view: &Preview| view.review_header_footer_text(tab, kind, replacement.into()).unwrap();
                let review = capture(&view);
                assert_eq!(review.comparison(), (original, replacement));
                assert!(review.respond(false).is_none());
                assert!(matches!(view.review_header_footer_text(tab, kind, "첫째\u{2028}둘째".into()), Err(DocumentError::InvalidRange)));
                let foreign = capture(&view).respond(true).unwrap();
                assert_eq!(view.apply_header_footer_text_review(Some(foreign_tab), foreign), Err(DocumentError::StaleVersion));
                let mut forged = capture(&view);
                forged.target.address.control = view.header_footer_for_edit(other).unwrap().unwrap().1.control;
                assert_eq!(view.apply_header_footer_text_review(Some(tab), forged.respond(true).unwrap()), Err(DocumentError::StaleVersion));
                let later_page = capture(&view).respond(true).unwrap();
                assert!(view.browse_page(PageDirection::Next).unwrap());
                assert_eq!(view.apply_header_footer_text_review(Some(tab), later_page), Err(DocumentError::StaleVersion));
                assert!(view.browse_page(PageDirection::Previous).unwrap());

                let wrapped = view.review_header_footer_text(tab, kind, "Wrap ".repeat(180)).unwrap().respond(true).unwrap();
                assert!(view.apply_header_footer_text_review(Some(tab), wrapped).is_err());
                assert_eq!(view.version, version);
                assert_eq!(view.editor.page_layout(version, 0..3).unwrap().pages, baseline);
                assert_eq!(view.editor.undo(version), Err(DocumentError::HistoryUnavailable));

                let stale = capture(&view).respond(true).unwrap();
                let (_, address, _) = view.header_footer_for_edit(kind).unwrap().unwrap();
                assert_eq!(view.apply_header_footer_text(version, address, original, "User changed it"), Ok(true));
                assert_ne!(view.version, version);
                assert_eq!(view.apply_header_footer_text_review(Some(tab), stale), Err(DocumentError::StaleVersion));
                view.open_file(path.clone()).unwrap();
                let version = view.version;
                let accepted = capture(&view).respond(true).unwrap();
                assert_eq!(view.apply_header_footer_text_review(Some(tab), accepted), Ok(true));
                assert_eq!(view.version.revision, version.revision + 1);
                let altered = view.editor.page_layout(view.version, 0..3).unwrap().pages;
                for index in [0, 1] {
                    let before = run(&baseline[index], original);
                    let after = run(&altered[index], replacement);
                    assert_eq!(after.font_weight, before.font_weight);
                    assert_eq!(after.font_size, before.font_size);
                    assert_eq!(run(&altered[index], sibling), run(&baseline[index], sibling));
                }
                assert_eq!(altered[2], baseline[2]);
                let output = scratch.path().join(format!("a025-{kind:?}.{ext}"));
                view.save_new_file(output.clone()).unwrap();
                let mut reader = open();
                let saved = reader.open_file(output).unwrap();
                let address = reader.direct_page_header_footer(saved, 1, kind).unwrap().unwrap();
                assert_eq!(reader.header_footer_text(saved, address), Ok(replacement));
                let undone = view.editor.undo(view.version).unwrap();
                assert_eq!(view.editor.page_layout(undone, 0..3).unwrap().pages, baseline);
                assert_eq!(view.editor.undo(undone), Err(DocumentError::HistoryUnavailable));
                assert_eq!(std::fs::read(&path).unwrap(), bytes);
                println!("A025 {ext} {kind:?}: text only, approvals, rollback, readback and Undo verified");
            }
        }
    }

    #[test]
    fn a023_approved_center_checks_owner_and_updates_later_pages_in_both_formats() {
        let seed = two_section_story_fixture();
        let scratch = tempfile::tempdir().unwrap();
        for (format, ext) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
            let bytes = seed.encode(format).unwrap();
            let path = scratch.path().join(format!("input.{ext}"));
            std::fs::write(&path, &bytes).unwrap();
            for (kind, target_text, sibling_text) in [
                (HeaderFooterKind::Header, "Header target", "Footer target"),
                (HeaderFooterKind::Footer, "Footer target", "Header target"),
            ] {
                let mut view = Preview::new().unwrap();
                view.open_file(path.clone()).unwrap();
                let version = view.version;
                let baseline = view.editor.page_layout(version, 0..3).unwrap().pages;
                assert_eq!(baseline.len(), 3);
                let review = view.review_header_footer_alignment(kind).unwrap();
                assert_ne!(review.comparison().0, ParagraphAlignment::Center);
                assert_eq!(review.comparison().1, ParagraphAlignment::Center);
                assert!(review.respond(false).is_none());
                assert_eq!(view.editor.undo(version), Err(DocumentError::HistoryUnavailable));

                let stale_page = view.review_header_footer_alignment(kind).unwrap().respond(true).unwrap();
                assert!(view.browse_page(PageDirection::Next).unwrap());
                assert_eq!(view.apply_header_footer_alignment_review(stale_page), Err(DocumentError::StaleVersion));
                assert!(view.browse_page(PageDirection::Previous).unwrap());

                let foreign = view.review_header_footer_alignment(kind).unwrap().respond(true).unwrap();
                let mut other = Preview::new().unwrap();
                other.open_file(path.clone()).unwrap();
                assert_eq!(other.apply_header_footer_alignment_review(foreign), Err(DocumentError::StaleVersion));
                assert_eq!(other.editor.undo(other.version), Err(DocumentError::HistoryUnavailable));

                let stale_revision = view.review_header_footer_alignment(kind).unwrap().respond(true).unwrap();
                let (current, address, original) = view.header_footer_for_edit(kind).unwrap().unwrap();
                let edited = format!("{original} changed");
                assert_eq!(view.apply_header_footer_text(current, address, &original, &edited), Ok(true));
                assert_eq!(view.version.revision, current.revision + 1);
                assert_eq!(view.apply_header_footer_alignment_review(stale_revision), Err(DocumentError::StaleVersion));
                view.open_file(path.clone()).unwrap();
                let version = view.version;
                let approved = view.review_header_footer_alignment(kind).unwrap().respond(true).unwrap();
                assert_eq!(view.apply_header_footer_alignment_review(approved), Ok(true));
                assert_eq!(view.version.revision, version.revision + 1);
                assert!(matches!(view.review_header_footer_alignment(kind), Err(DocumentError::InvalidRange)));
                let changed = view.editor.page_layout(view.version, 0..3).unwrap().pages;
                for index in [0, 1] {
                    assert!(run(&changed[index], target_text).bounds.x > run(&baseline[index], target_text).bounds.x);
                    assert_eq!(run(&changed[index], sibling_text), run(&baseline[index], sibling_text));
                }
                assert_eq!(changed[2], baseline[2]);

                let output = scratch.path().join(format!("saved-{kind:?}.{ext}"));
                view.save_new_file(output.clone()).unwrap();
                let mut reader = open();
                let saved = reader.open_file(output).unwrap();
                let address = reader.direct_page_header_footer(saved, 1, kind).unwrap().unwrap();
                assert_eq!(reader.header_footer_text(saved, address), Ok(target_text));
                assert_eq!(reader.header_footer_alignment(saved, address), Ok(ParagraphAlignment::Center));
                let restored = view.editor.undo(view.version).unwrap();
                assert_eq!(view.editor.page_layout(restored, 0..3).unwrap().pages, baseline);
                assert_eq!(view.editor.undo(restored), Err(DocumentError::HistoryUnavailable));
                assert_eq!(std::fs::read(&path).unwrap(), bytes);
            }
        }
    }

    #[test]
    fn a023_review_refuses_a_parity_only_slot() {
        let mut seed = rhwp_wrap::new_document(NewDocument::default()).unwrap();
        let address = seed.create_header_footer(0, rhwp_wrap::HeaderFooterKind::Header, rhwp_wrap::HeaderFooterPages::Odd).unwrap();
        seed.replace_header_footer_text(address, 0..0, "Odd header").unwrap();
        let scratch = tempfile::tempdir().unwrap();
        for (format, ext) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
            let bytes = seed.encode(format).unwrap();
            let path = scratch.path().join(format!("odd.{ext}"));
            std::fs::write(&path, &bytes).unwrap();
            let mut view = Preview::new().unwrap();
            view.open_file(path.clone()).unwrap();
            let target = view.header_footer_for_format(HeaderFooterKind::Header).unwrap().unwrap();
            assert_eq!(target.address.pages, HeaderFooterPages::Odd);
            assert!(matches!(view.review_header_footer_alignment(HeaderFooterKind::Header), Err(DocumentError::Unsupported)));
            let tab = DocumentTabId::new(1).unwrap();
            assert!(matches!(view.review_header_footer_bold(tab, HeaderFooterKind::Header), Err(DocumentError::Unsupported)));
            assert_eq!(view.editor.undo(view.version), Err(DocumentError::HistoryUnavailable));
            assert_eq!(std::fs::read(path).unwrap(), bytes);
        }
    }

    #[test]
    fn a024_approved_bold_checks_owner_and_updates_later_pages_in_both_formats() {
        use jueony_editor_native::FontWeight;

        let seed = two_section_story_fixture();
        let tab = DocumentTabId::new(1).unwrap();
        let other_tab = DocumentTabId::new(2).unwrap();
        let scratch = tempfile::tempdir().unwrap();
        for (format, ext) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
            let bytes = seed.encode(format).unwrap();
            let path = scratch.path().join(format!("input.{ext}"));
            std::fs::write(&path, &bytes).unwrap();
            for (kind, target, sibling) in [
                (HeaderFooterKind::Header, "Header target", "Footer target"),
                (HeaderFooterKind::Footer, "Footer target", "Header target"),
            ] {
                let mut view = Preview::new().unwrap();
                view.open_file(path.clone()).unwrap();
                let baseline = view.editor.page_layout(view.version, 0..3).unwrap().pages;
                let review = view.review_header_footer_bold(tab, kind).unwrap();
                assert_eq!(review.comparison(), (false, true));
                assert!(review.respond(false).is_none());

                let stale_tab = view.review_header_footer_bold(tab, kind).unwrap().respond(true).unwrap();
                assert_eq!(view.apply_header_footer_bold_review(Some(other_tab), stale_tab), Err(DocumentError::StaleVersion));
                assert_eq!(view.editor.undo(view.version), Err(DocumentError::HistoryUnavailable));

                let stale = view.review_header_footer_bold(tab, kind).unwrap().respond(true).unwrap();
                assert!(view.browse_page(PageDirection::Next).unwrap());
                assert_eq!(view.apply_header_footer_bold_review(Some(tab), stale), Err(DocumentError::StaleVersion));
                assert!(view.browse_page(PageDirection::Previous).unwrap());
                let foreign = view.review_header_footer_bold(tab, kind).unwrap().respond(true).unwrap();
                let mut other = Preview::new().unwrap();
                other.open_file(path.clone()).unwrap();
                assert_eq!(other.apply_header_footer_bold_review(Some(tab), foreign), Err(DocumentError::StaleVersion));
                assert_eq!(other.editor.undo(other.version), Err(DocumentError::HistoryUnavailable));

                let stale = view.review_header_footer_bold(tab, kind).unwrap().respond(true).unwrap();
                let (version, address, original) = view.header_footer_for_edit(kind).unwrap().unwrap();
                let edited = format!("{original} changed");
                assert_eq!(view.apply_header_footer_text(version, address, &original, &edited), Ok(true));
                assert_eq!(view.version.revision, version.revision + 1);
                assert_eq!(view.apply_header_footer_bold_review(Some(tab), stale), Err(DocumentError::StaleVersion));
                view.open_file(path.clone()).unwrap();

                let version = view.version;
                let approved = view.review_header_footer_bold(tab, kind).unwrap().respond(true).unwrap();
                assert_eq!(view.apply_header_footer_bold_review(Some(tab), approved), Ok(true));
                assert_eq!(view.version.revision, version.revision + 1);
                assert!(matches!(view.review_header_footer_bold(tab, kind), Err(DocumentError::InvalidRange)));
                let changed = view.editor.page_layout(view.version, 0..3).unwrap().pages;
                for index in [0, 1] {
                    let before = run(&baseline[index], target);
                    let after = run(&changed[index], target);
                    assert_eq!(before.font_weight, FontWeight::Regular);
                    assert_eq!(after.font_weight, FontWeight::Bold);
                    assert_eq!(after.font_size, before.font_size);
                    assert_eq!(after.font_family, before.font_family);
                    assert_eq!(after.underline, before.underline);
                    assert_eq!(after.font_slant, before.font_slant);
                    assert_eq!(run(&changed[index], sibling), run(&baseline[index], sibling));
                }
                assert_eq!(changed[2], baseline[2]);
                let output = scratch.path().join(format!("bold-{kind:?}.{ext}"));
                view.save_new_file(output.clone()).unwrap();
                let mut reader = open();
                let saved = reader.open_file(output).unwrap();
                let address = reader.direct_page_header_footer(saved, 1, kind).unwrap().unwrap();
                assert_eq!(reader.header_footer_bold(saved, address), Ok(true));
                assert_eq!(reader.header_footer_text(saved, address), Ok(target));
                let restored = view.editor.undo(view.version).unwrap();
                assert_eq!(view.editor.page_layout(restored, 0..3).unwrap().pages, baseline);
                assert_eq!(view.editor.undo(restored), Err(DocumentError::HistoryUnavailable));
                assert_eq!(std::fs::read(&path).unwrap(), bytes);
            }
        }
    }
}
