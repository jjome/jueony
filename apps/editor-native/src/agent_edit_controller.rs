use std::cell::RefCell;

use crate::agent_review::{
    AddBookmarkCall, AgentReviewText, AgentToolPortError, BookmarkTarget, DeleteBookmarkCall, DeleteBookmarkTarget,
    RenameBookmarkCall, RenameBookmarkTarget, ReplacePrimaryCall, ReplacePrimaryTarget, SplitPrimaryCall, SplitPrimaryTarget, WindowAgentReview,
};
use crate::model_session::{ModelSession, PendingDocumentEdit, ReadRangeReceipt, ReadRangeStamp};
use crate::preview::Preview;

#[cfg(all(test, feature = "native-isolated-desktop-tests", feature = "model-loopback-tests"))]
thread_local! {
    pub(crate) static UNREADABLE_APPLIED_RANGE_REVIEW: std::cell::Cell<Option<usize>> =
        const { std::cell::Cell::new(None) };
}

#[cfg(test)]
#[path = "agent_edit_controller_paragraph_tabs_test.rs"]
mod paragraph_tabs_tests;

#[cfg(test)]
#[path = "agent_edit_controller_paragraph_decoration_test.rs"]
mod paragraph_decoration_tests;

#[cfg(test)]
#[path = "agent_edit_controller_strict_port_test.rs"]
pub(crate) mod strict_port_tests;

pub(crate) enum ReviewDecision {
    Ignored,
    Queue,
    Notice(String),
}

pub(crate) enum ReviewApplication {
    Unchanged,
    Ignored,
    Changed,
    ChangedWithHistoryError,
    ChangedWithUnverifiedReadRange { history_failed: bool },
    Notice(String),
}

fn story_creation_error(error: jueony_editor_native::DocumentError) -> String {
    use jueony_editor_native::DocumentError;
    match error {
        DocumentError::HeaderFooterAlreadyDeclared => "현재 구역에 해당 머리말 또는 꼬리말이 이미 있습니다.",
        DocumentError::StaleVersion => "확인한 탭, 구역 또는 본문 위치가 바뀌었습니다.",
        _ => "현재 구역에서는 빈 머리말 또는 꼬리말 선언을 제안할 수 없습니다.",
    }.into()
}

impl ModelSession {
    pub(crate) fn prepare_document_review(
        &self, preview: &Preview, mut review: WindowAgentReview,
        receive: impl FnOnce(&mut WindowAgentReview) -> Result<AgentReviewText, AgentToolPortError>,
    ) -> Result<(usize, AgentReviewText), String> {
        if self.has_review() {
            return Err("이미 검토 중인 AI 제안이 있습니다.".into());
        }
        if !preview.is_current_version(review.version()) {
            return Err("응답을 기다리는 동안 문서가 바뀌어 이 제안은 적용할 수 없습니다.".into());
        }
        if !preview.matches_agent_review_selection(&review) {
            return Err("응답을 기다리는 동안 선택 범위가 바뀌어 이 제안을 표시할 수 없습니다.".into());
        }
        preview.check_agent_read_range_source(&review).map_err(|error| error.to_string())?;
        let comparison = receive(&mut review).map_err(|error| error.to_string())?;
        self.stage_prepared_document_review(preview, review, comparison)
    }

    pub(crate) fn stage_prepared_document_review(
        &self, preview: &Preview, review: WindowAgentReview, comparison: AgentReviewText,
    ) -> Result<(usize, AgentReviewText), String> {
        if self.has_request() || self.has_review() {
            return Err("이미 진행 중인 AI 요청이 있습니다.".into());
        }
        if !preview.is_current_version(review.version()) || !preview.matches_agent_review_selection(&review) {
            return Err("검토 대상 문서 또는 선택 범위가 바뀌었습니다.".into());
        }
        if comparison.changed == 0 {
            return Err("변경 전과 변경 후가 같습니다.".into());
        }
        let id = self.stage_review(PendingDocumentEdit::ReplaceBody(review)).ok_or("AI 검토 요청을 시작할 수 없습니다.")?;
        Ok((id, comparison))
    }

    pub(crate) fn prepare_bookmark_review(
        &self, preview: &Preview, target: BookmarkTarget, calls: Vec<AddBookmarkCall>,
    ) -> Result<(usize, AgentReviewText), String> {
        self.stage_internal_review(|| preview.propose_agent_bookmark(target, calls)
            .map(|(review, text)| (PendingDocumentEdit::Bookmark(review), text)))
    }

    pub(crate) fn prepare_bookmark_rename(
        &self, preview: &Preview, target: RenameBookmarkTarget, calls: Vec<RenameBookmarkCall>,
    ) -> Result<(usize, AgentReviewText), String> {
        self.stage_internal_review(|| preview.propose_agent_bookmark_rename(target, calls)
            .map(|(review, text)| (PendingDocumentEdit::Bookmark(review), text)))
    }

    pub(crate) fn prepare_bookmark_delete(
        &self, preview: &Preview, target: DeleteBookmarkTarget, calls: Vec<DeleteBookmarkCall>,
    ) -> Result<(usize, AgentReviewText), String> {
        self.stage_internal_review(|| preview.propose_agent_bookmark_delete(target, calls)
            .map(|(review, text)| (PendingDocumentEdit::DeleteBookmark(review), text)))
    }

    pub(crate) fn prepare_split_primary(
        &self, preview: &Preview, target: SplitPrimaryTarget, calls: &[SplitPrimaryCall],
    ) -> Result<(usize, AgentReviewText), String> {
        self.stage_internal_review(|| preview.propose_agent_split_primary(target, calls)
            .map(|(review, text)| (PendingDocumentEdit::SplitPrimary(review), text))
            .map_err(|error| error.to_string()))
    }

    pub(crate) fn prepare_simple_cell_text(
        &self, preview: &Preview, tab: u64, target: crate::agent_review::SimpleCellTextTarget, replacement: String,
    ) -> Result<(usize, AgentReviewText), String> {
        self.stage_internal_review(|| {
            preview.check_simple_cell_text(tab, &target).map_err(|error| error.to_string())?;
            if let Some(proof) = target.citation() {
                drop(proof.hold().map_err(|error| error.to_string())?);
            }
            let (review, text) = target.propose(&[ReplacePrimaryCall { slot: 0, replacement }])
                .map_err(|error| error.to_string())?;
            Ok((PendingDocumentEdit::SimpleCellText(review), text))
        })
    }

    pub(crate) fn prepare_replace_primary(
        &self, preview: &Preview, target: ReplacePrimaryTarget, calls: &[ReplacePrimaryCall],
    ) -> Result<(usize, AgentReviewText), String> {
        self.stage_internal_review(|| {
            let (review, text) = preview.propose_agent_replace_primary(target, calls).map_err(|error| error.to_string())?;
            if text.changed == 0 {
                return Err("변경 전과 변경 후가 같습니다.".into());
            }
            Ok((PendingDocumentEdit::ReplacePrimary(review), text))
        })
    }

    pub(crate) fn prepare_rectangle_merge(
        &self, preview: &Preview, tab: u64, target: crate::agent_review::RectangleMergeTarget,
    ) -> Result<(usize, AgentReviewText), String> {
        self.stage_internal_review(|| preview.propose_agent_rectangle_merge(tab, target)
            .map(|(review, text)| (PendingDocumentEdit::RectangleMerge(tab, review), text))
            .map_err(|error| error.to_string()))
    }

    pub(crate) fn prepare_repeat_titles(
        &self, preview: &Preview, tab: u64, target: crate::agent_review::agent_repeat_titles::RepeatTitlesTarget,
    ) -> Result<(usize, AgentReviewText), String> {
        self.stage_internal_review(|| preview.propose_agent_repeat_titles(tab, target)
            .map(|(review, text)| (PendingDocumentEdit::RepeatTitles(tab, review), text))
            .map_err(|error| error.to_string()))
    }

    /// G047·G048·G049: stages a locally captured HWPX table geometry change after its dry run.
    pub(crate) fn prepare_table_geometry(
        &self, preview: &Preview, tab: u64, target: crate::agent_review::agent_table_geometry::TableGeometryTarget,
    ) -> Result<(usize, AgentReviewText), String> {
        self.stage_internal_review(|| preview.propose_agent_table_geometry(tab, target)
            .map(|(review, text)| (PendingDocumentEdit::TableGeometry(tab, review), text))
            .map_err(|error| error.to_string()))
    }

    pub(crate) fn prepare_join_tables(
        &self, preview: &Preview, target: crate::agent_review::JoinTablesTarget,
        tab: Option<u64>,
    ) -> Result<(usize, AgentReviewText), String> {
        self.stage_internal_review(|| preview.propose_agent_join_tables(target, tab)
            .map(|(review, text)| (PendingDocumentEdit::JoinTables(review), text))
            .map_err(|error| error.to_string()))
    }

    pub(crate) fn prepare_table_page_break(
        &self, preview: &Preview, tab: u64, review: crate::agent_review::agent_table_page_break::PageBreakReview,
        text: AgentReviewText,
    ) -> Result<(usize, AgentReviewText), String> {
        self.stage_internal_review(|| {
            preview.check_agent_table_page_break(tab, &review).map_err(|error| error.to_string())?;
            Ok((PendingDocumentEdit::TablePageBreak(tab, review), text))
        })
    }

    pub(crate) fn prepare_section_merge(
        &self, preview: &Preview, tab: u64, review: crate::agent_review::section_merge::SectionMergeReview,
    ) -> Result<(usize, AgentReviewText), String> {
        self.stage_internal_review(|| {
            preview.check_agent_section_merge(tab, &review).map_err(|error| error.to_string())?;
            let text = review.comparison();
            Ok((PendingDocumentEdit::SectionMerge(tab, review), text))
        })
    }

    pub(crate) fn prepare_subdivision(
        &self, preview: &Preview, target: crate::agent_review::SubdivisionTarget,
        calls: Option<&[crate::agent_review::SubdivisionCall]>,
    ) -> Result<(usize, AgentReviewText), String> {
        self.stage_internal_review(|| preview.propose_agent_subdivision(target, calls)
            .map(|(review, text)| (PendingDocumentEdit::Subdivision(review), text))
            .map_err(|error| error.to_string()))
    }

    pub(crate) fn prepare_stored_sum(
        &self, preview: &Preview, tab: Option<u64>, target: crate::preview::table_calculation::StoredSumReview,
    ) -> Result<(usize, AgentReviewText), String> {
        self.stage_internal_review(|| {
            preview.check_agent_stored_sum(tab, &target).map_err(|error| error.to_string())?;
            // A proposed expression and format must evaluate on this document before review.
            let target = preview.bind_agent_formula_proposal(target).map_err(|error| error.to_string())?;
            let comparison = target.comparison();
            Ok((PendingDocumentEdit::StoredSum(target), comparison))
        })
    }

    pub(crate) fn prepare_formula_fill(
        &self, preview: &Preview, tab: Option<u64>, target: crate::preview::formula_fill_agent::FormulaFillReview,
    ) -> Result<(usize, AgentReviewText), String> {
        self.stage_internal_review(|| {
            preview.check_agent_formula_fill(tab, &target).map_err(|error| error.to_string())?;
            let comparison = target.comparison();
            Ok((PendingDocumentEdit::FormulaFill(target), comparison))
        })
    }

    pub(crate) fn prepare_month_fill(
        &self, preview: &Preview, tab: Option<u64>, target: crate::preview::month_fill_agent::MonthFillTarget,
    ) -> Result<(usize, AgentReviewText), String> {
        self.stage_internal_review(|| {
            preview.check_agent_month_fill(tab, &target).map_err(|error| error.to_string())?;
            let comparison = target.comparison();
            Ok((PendingDocumentEdit::MonthFill(target), comparison))
        })
    }

    pub(crate) fn prepare_section_tabs(
        &self, preview: &Preview, tab: Option<u64>, target: crate::agent_review::section_tabs::SectionTabsTarget,
    ) -> Result<(usize, AgentReviewText), String> {
        self.stage_internal_review(|| {
            preview.check_agent_section_tabs(tab, &target).map_err(|error| error.to_string())?;
            let comparison = target.review.comparison();
            Ok((PendingDocumentEdit::SectionTabs(target), comparison))
        })
    }

    pub(crate) fn prepare_positioned_nested_caption(
        &self, preview: &Preview, scope: crate::agent_review::next_paragraph_style::NextStyleScope,
        review: crate::preview::nested_table_read::PositionedNestedCaptionReview,
    ) -> Result<(usize, AgentReviewText), String> {
        self.stage_internal_review(|| {
            preview.check_agent_positioned_nested_caption(scope, &review).map_err(|error| error.to_string())?;
            let comparison = review.comparison();
            Ok((PendingDocumentEdit::PositionedNestedCaption(review), comparison))
        })
    }

    /// N006: stages the confirmed nested cell line replacement after rechecking it.
    pub(crate) fn prepare_nested_cell_text(
        &self, preview: &Preview, scope: crate::agent_review::next_paragraph_style::NextStyleScope,
        review: crate::preview::nested_table_read::NestedCellTextReview,
    ) -> Result<(usize, AgentReviewText), String> {
        self.stage_internal_review(|| {
            preview.check_agent_nested_cell_text(scope, &review).map_err(|error| error.to_string())?;
            let comparison = review.comparison();
            Ok((PendingDocumentEdit::NestedCellText(review), comparison))
        })
    }

    /// G132: stages the confirmed nested merge or split after rechecking it.
    pub(crate) fn prepare_nested_span(
        &self, preview: &Preview, scope: crate::agent_review::next_paragraph_style::NextStyleScope,
        review: crate::preview::nested_table_read::NestedSpanReview,
    ) -> Result<(usize, AgentReviewText), String> {
        self.stage_internal_review(|| {
            preview.check_agent_nested_span(scope, &review).map_err(|error| error.to_string())?;
            let comparison = review.comparison();
            Ok((PendingDocumentEdit::NestedSpan(review), comparison))
        })
    }

    pub(crate) fn prepare_table_row_split(
        &self, preview: &Preview, scope: crate::agent_review::next_paragraph_style::NextStyleScope,
        review: crate::preview::table_cell_size::TableRowSplitReview,
    ) -> Result<(usize, AgentReviewText), String> {
        self.stage_internal_review(|| {
            preview.check_agent_table_row_split(scope, &review).map_err(|error| error.to_string())?;
            let comparison = review.comparison();
            Ok((PendingDocumentEdit::TableRowSplit(review), comparison))
        })
    }

    pub(crate) fn prepare_section_columns(
        &self, preview: &Preview, tab: Option<u64>, review: crate::preview::SectionColumnsReview,
    ) -> Result<(usize, AgentReviewText), String> {
        self.stage_internal_review(|| {
            preview.check_agent_section_columns(tab, &review).map_err(|error| error.to_string())?;
            let comparison = review.comparison();
            Ok((PendingDocumentEdit::SectionColumns(review), comparison))
        })
    }

    pub(crate) fn prepare_section_paper(
        &self, preview: &Preview, tab: Option<u64>, target: crate::agent_review::section_paper::SectionPaperTarget,
    ) -> Result<(usize, AgentReviewText), String> {
        self.stage_internal_review(|| {
            preview.check_agent_section_paper(tab, &target).map_err(|error| error.to_string())?;
            let comparison = target.review.comparison();
            Ok((PendingDocumentEdit::SectionPaper(target), comparison))
        })
    }

    /// NR-13: stages a section layout change the model proposed for the regular review and single apply.
    pub(crate) fn prepare_section_layout(
        &self, preview: &Preview, tab: Option<u64>, target: crate::agent_review::section_layout::SectionLayoutTarget,
    ) -> Result<(usize, AgentReviewText), String> {
        self.stage_internal_review(|| {
            preview.check_agent_section_layout(tab, &target).map_err(|error| error.to_string())?;
            let comparison = target.review.comparison();
            Ok((PendingDocumentEdit::SectionLayout(target), comparison))
        })
    }

    pub(crate) fn prepare_section_break(
        &self, preview: &Preview, tab: Option<u64>, target: crate::agent_review::SectionBreakTarget,
    ) -> Result<(usize, AgentReviewText), String> {
        self.stage_internal_review(|| {
            preview.check_agent_section_break(tab, &target).map_err(|error| error.to_string())?;
            let comparison = target.comparison();
            Ok((PendingDocumentEdit::SectionBreak(target), comparison))
        })
    }

    pub(crate) fn prepare_page_hide(
        &self, preview: &Preview, tab: Option<u64>, target: crate::agent_review::PageHideTarget,
    ) -> Result<(usize, AgentReviewText), String> {
        self.stage_internal_review(|| {
            preview.check_agent_page_hide(tab, &target).map_err(|error| error.to_string())?;
            let comparison = target.comparison();
            Ok((PendingDocumentEdit::PageHide(target), comparison))
        })
    }
    pub(crate) fn prepare_line_numbers(
        &self, preview: &Preview, tab: Option<u64>, target: crate::agent_review::LineNumberTarget,
    ) -> Result<(usize, AgentReviewText), String> {
        self.stage_internal_review(|| {
            preview.check_agent_line_numbers(tab, &target).map_err(|error| error.to_string())?;
            let comparison = target.comparison();
            Ok((PendingDocumentEdit::LineNumbers(target), comparison))
        })
    }

    pub(crate) fn prepare_solid_background(
        &self, preview: &Preview, tab: Option<u64>, original_tab: Option<u64>,
        target: crate::preview::SolidBackgroundAgentReview,
    ) -> Result<(usize, AgentReviewText), String> {
        self.stage_internal_review(|| {
            if tab != original_tab || !preview.check_agent_solid_background(&target) {
                return Err("확인한 단색 배경 구역이나 문서가 바뀌었습니다.".into());
            }
            let comparison = target.review_text();
            Ok((PendingDocumentEdit::SolidBackground(original_tab, target), comparison))
        })
    }

    pub(crate) fn prepare_master_line(
        &self, preview: &Preview, tab: Option<u64>, original_tab: Option<u64>,
        target: crate::preview::MasterLineAgentReview,
    ) -> Result<(usize, AgentReviewText), String> {
        self.stage_internal_review(|| {
            if tab != original_tab || !preview.check_agent_master_line(&target) {
                return Err("확인한 바탕쪽 구역이나 문서가 바뀌었습니다.".into());
            }
            let comparison = target.review_text();
            Ok((PendingDocumentEdit::MasterLine(original_tab, target), comparison))
        })
    }

    /// N012: pins the named style, its link and every linked range, preflights the change on a
    /// same-format copy and stages it for the regular review and single apply.
    pub(crate) fn prepare_character_style_definition(
        &self, preview: &Preview, scope: crate::agent_review::next_paragraph_style::NextStyleScope,
        call: &crate::agent_review::character_style_definition::CharacterStyleDefinitionCall,
    ) -> Result<(usize, AgentReviewText), String> {
        self.stage_internal_review(|| {
            if scope.0.is_none() {
                return Err("현재 문서 탭이 없습니다.".to_owned());
            }
            let (review, comparison) = preview.review_character_style_definition(scope, call).map_err(|error| error.to_string())?;
            Ok((PendingDocumentEdit::CharacterStyleDefinition(review), comparison))
        })
    }

    /// N011: pins the chosen source style, the source bytes, this document's style list and the
    /// tab and workspace scope, preflights the import on a same-format copy and stages it for the
    /// regular review and single apply.
    pub(crate) fn prepare_style_import(
        &self, preview: &Preview, scope: crate::agent_review::next_paragraph_style::NextStyleScope,
        source: crate::agent_review::style_import::StyleImportSource,
        call: &crate::agent_review::style_import::StyleImportCall,
    ) -> Result<(usize, AgentReviewText), String> {
        self.stage_internal_review(|| {
            let (review, comparison) = preview.review_style_import(scope, source, call).map_err(|error| error.to_string())?;
            Ok((PendingDocumentEdit::StyleImport(review), comparison))
        })
    }

    /// N013: pins the chosen gallery entry, the workspace, this document's style lists and the tab
    /// and workspace scope, preflights the import on a same-format copy and stages it for the
    /// regular review and single apply.
    pub(crate) fn prepare_gallery_import(
        &self, preview: &Preview, scope: crate::agent_review::next_paragraph_style::NextStyleScope,
        source: crate::agent_review::gallery_import::GalleryImportSource,
        call: &crate::agent_review::gallery_import::GalleryImportCall,
    ) -> Result<(usize, AgentReviewText), String> {
        self.stage_internal_review(|| {
            let (review, comparison) = preview.review_gallery_import(scope, source, call).map_err(|error| error.to_string())?;
            Ok((PendingDocumentEdit::GalleryImport(review), comparison))
        })
    }

    /// N013: pins the style, its neighbor, this document's style list and the tab and workspace
    /// scope, preflights the move on a same-format copy and stages it for the regular review and
    /// single apply.
    pub(crate) fn prepare_style_order(
        &self, preview: &Preview, scope: crate::agent_review::next_paragraph_style::NextStyleScope,
        call: &crate::agent_review::style_order::StyleOrderCall,
    ) -> Result<(usize, AgentReviewText), String> {
        self.stage_internal_review(|| {
            let (review, comparison) = preview.review_style_order(scope, call).map_err(|error| error.to_string())?;
            Ok((PendingDocumentEdit::StyleOrder(review), comparison))
        })
    }

    /// N013: stages a number key reassignment the window already checked on a copy of its keys.
    /// It is not a document edit; the window applies it after the approval.
    pub(crate) fn prepare_style_shortcut(
        &self, review: crate::agent_review::style_shortcut::StyleShortcutReview, comparison: AgentReviewText,
    ) -> Result<(usize, AgentReviewText), String> {
        self.stage_internal_review(|| Ok((PendingDocumentEdit::StyleShortcut(review), comparison)))
    }

    pub(crate) fn prepare_style_rename(
        &self, preview: &Preview, tab: Option<crate::document_tabs::DocumentTabId>,
        target: crate::agent_review::style_rename::RenameReview, comparison: AgentReviewText,
    ) -> Result<(usize, AgentReviewText), String> {
        self.stage_internal_review(|| {
            let tab = tab.ok_or("현재 문서 탭이 없습니다.")?;
            preview.check_reviewed_style_rename(tab, &target).map_err(|error| error.to_string())?;
            Ok((PendingDocumentEdit::StyleRename(target), comparison))
        })
    }

    pub(crate) fn prepare_header_footer_alignment(
        &self, preview: &Preview, tab: Option<u64>, original_tab: Option<u64>,
        target: crate::preview::HeaderFooterAlignmentReview,
    ) -> Result<(usize, AgentReviewText), String> {
        self.stage_internal_review(|| {
            if tab != original_tab || preview.check_header_footer_alignment_review(&target).is_err() {
                return Err("확인한 머리말·꼬리말 위치나 문서가 바뀌었습니다.".into());
            }
            let comparison = target.review_text();
            Ok((PendingDocumentEdit::HeaderFooterAlignment(original_tab, target), comparison))
        })
    }

    pub(crate) fn prepare_next_style(
        &self, preview: &Preview, scope: crate::agent_review::next_paragraph_style::NextStyleScope,
        target: crate::agent_review::next_paragraph_style::NextStyleReview,
    ) -> Result<(usize, AgentReviewText), String> {
        self.stage_internal_review(|| {
            let comparison = preview.check_next_style_review(&target, scope).map_err(|error| error.to_string())?;
            Ok((PendingDocumentEdit::NextStyle(target), comparison))
        })
    }

    pub(crate) fn prepare_body_weight(
        &self, preview: &Preview, scope: crate::agent_review::next_paragraph_style::NextStyleScope,
        target: crate::agent_review::body_weight::BodyWeightReview,
    ) -> Result<(usize, AgentReviewText), String> {
        self.stage_internal_review(|| {
            preview.check_body_weight_review(scope, &target).map_err(|error| error.to_string())?;
            let comparison = target.comparison();
            Ok((PendingDocumentEdit::BodyWeight(target), comparison))
        })
    }
    pub(crate) fn prepare_body_paragraph_format(
        &self, preview: &Preview, scope: crate::agent_review::next_paragraph_style::NextStyleScope,
        target: crate::agent_review::body_paragraph_format::BodyParagraphFormatReview,
    ) -> Result<(usize, AgentReviewText), String> {
        self.stage_internal_review(|| {
            preview.check_body_paragraph_format_review(scope, &target).map_err(|error| error.to_string())?;
            let comparison = target.comparison();
            Ok((PendingDocumentEdit::BodyParagraphFormat(target), comparison))
        })
    }

    pub(crate) fn prepare_model_paragraph_decoration(
        &self, preview: &Preview, scope: crate::agent_review::next_paragraph_style::NextStyleScope,
        target: crate::agent_review::paragraph_decoration::ParagraphDecorationReview,
    ) -> Result<(usize, AgentReviewText), String> {
        self.stage_internal_review(|| {
            preview.check_paragraph_decoration_review(scope, &target).map_err(|error| error.to_string())?;
            let comparison = target.comparison();
            Ok((PendingDocumentEdit::ParagraphDecoration(target), comparison))
        })
    }

    pub(crate) fn prepare_apply_style(
        &self, preview: &Preview, scope: crate::agent_review::next_paragraph_style::NextStyleScope,
        target: crate::agent_review::style_apply::ApplyStyleReview,
    ) -> Result<(usize, AgentReviewText), String> {
        self.stage_internal_review(|| {
            let comparison = preview.check_apply_style_review(&target, scope).map_err(|error| error.to_string())?;
            Ok((PendingDocumentEdit::ApplyStyle(target), comparison))
        })
    }

    pub(crate) fn prepare_header_footer_creation(
        &self, preview: &Preview, tab: crate::document_tabs::DocumentTabId, kind: jueony_editor_native::HeaderFooterKind,
    ) -> Result<(usize, AgentReviewText), String> {
        self.stage_internal_review(|| {
            let review = preview.prepare_header_footer_creation(tab, kind).map_err(story_creation_error)?;
            let comparison = review.comparison();
            Ok((PendingDocumentEdit::HeaderFooterCreation(review), comparison))
        })
    }

    pub(crate) fn stage_provider_header_footer_creation(
        &self, preview: &Preview, tab: Option<crate::document_tabs::DocumentTabId>,
        review: crate::preview::HeaderFooterCreationReview,
    ) -> Result<(usize, AgentReviewText), String> {
        self.stage_internal_review(|| {
            preview.check_header_footer_creation(tab, &review).map_err(story_creation_error)?;
            let comparison = review.comparison();
            Ok((PendingDocumentEdit::HeaderFooterCreation(review), comparison))
        })
    }

    pub(crate) fn stage_provider_header_footer_deletion(
        &self, preview: &Preview, tab: Option<crate::document_tabs::DocumentTabId>,
        review: crate::preview::HeaderFooterDeletionReview, comparison: AgentReviewText,
    ) -> Result<(usize, AgentReviewText), String> {
        self.stage_internal_review(|| {
            preview.check_header_footer_deletion(tab, &review).map_err(|error| format!("{error:?}"))?;
            Ok((PendingDocumentEdit::HeaderFooterDeletion(review), comparison))
        })
    }

    pub(crate) fn prepare_header_footer_deletion(
        &self, preview: &Preview, tab: crate::document_tabs::DocumentTabId, kind: jueony_editor_native::HeaderFooterKind,
    ) -> Result<(usize, AgentReviewText), String> {
        self.stage_internal_review(|| {
            let (review, comparison) = preview.prepare_header_footer_deletion(tab, kind)
                .map_err(|_| "현재 구역에 직접 선언된 단순 한 줄 머리말 또는 꼬리말을 선택하세요.")?;
            Ok((PendingDocumentEdit::HeaderFooterDeletion(review), comparison))
        })
    }

    pub(crate) fn prepare_header_footer_bold(
        &self, preview: &Preview, tab: Option<crate::document_tabs::DocumentTabId>,
        target: crate::preview::HeaderFooterBoldReview,
    ) -> Result<(usize, AgentReviewText), String> {
        self.stage_internal_review(|| {
            preview.check_header_footer_bold_review(tab, &target)
                .map_err(|_| "확인한 머리말·꼬리말 위치나 문서가 바뀌었습니다.")?;
            let comparison = target.review_text();
            Ok((PendingDocumentEdit::HeaderFooterBold(target), comparison))
        })
    }

    pub(crate) fn prepare_blank_table(
        &self, preview: &Preview, tab: Option<u64>, captured_tab: u64, target: crate::agent_review::blank_table::BlankTableReview,
    ) -> Result<(usize, AgentReviewText), String> {
        self.stage_internal_review(|| {
            if tab != Some(captured_tab) { return Err("확인한 문서 탭이 바뀌었습니다.".into()); }
            preview.check_agent_blank_table(&target).map_err(|error| error.to_string())?;
            let comparison = target.comparison();
            Ok((PendingDocumentEdit::BlankTable(captured_tab, target), comparison))
        })
    }

    pub(crate) fn prepare_body_paragraph_insert(
        &self, preview: &Preview, scope: crate::agent_review::next_paragraph_style::NextStyleScope, captured_scope: crate::agent_review::next_paragraph_style::NextStyleScope, target: crate::agent_review::body_paragraph_insert::BodyParagraphInsertReview,
    ) -> Result<(usize, AgentReviewText), String> {
        self.stage_internal_review(|| {
            if scope != captured_scope {
                return Err("확인한 업무나 문서 탭이 바뀌었습니다.".into());
            }
            preview.check_agent_body_insert(&target).map_err(|error| error.to_string())?;
            let comparison = target.comparison();
            Ok((PendingDocumentEdit::BodyParagraphInsert(captured_scope, target), comparison))
        })
    }

    pub(crate) fn prepare_style_create(
        &self, preview: &Preview, tab: Option<crate::document_tabs::DocumentTabId>,
        target: crate::agent_review::style_create::CreateStyleReview, comparison: AgentReviewText,
    ) -> Result<(usize, AgentReviewText), String> {
        self.stage_internal_review(|| {
            let tab = tab.ok_or("현재 문서 탭이 없습니다.")?;
            preview.check_style_creation(tab, &target).map_err(|error| error.to_string())?;
            Ok((PendingDocumentEdit::StyleCreate(target), comparison))
        })
    }

    pub(crate) fn prepare_outline(
        &self, preview: &Preview, scope: crate::agent_review::next_paragraph_style::NextStyleScope,
        target: crate::agent_review::paragraph_outline::OutlineReview,
    ) -> Result<(usize, AgentReviewText), String> {
        self.stage_internal_review(|| {
            preview.check_outline_review(&target, scope).map_err(|error| error.to_string())?;
            let comparison = target.comparison();
            Ok((PendingDocumentEdit::Outline(target), comparison))
        })
    }

    pub(crate) fn prepare_paragraph_decoration(
        &self, preview: &Preview, scope: crate::agent_review::next_paragraph_style::NextStyleScope,
        kind: crate::agent_review::paragraph_decoration::ParagraphDecoration, color: [u8; 3],
    ) -> Result<(usize, AgentReviewText), String> {
        self.stage_internal_review(|| {
            let target = preview.prepare_paragraph_decoration_review(scope, kind, color).map_err(|error| error.to_string())?;
            let comparison = target.comparison();
            Ok((PendingDocumentEdit::ParagraphDecoration(target), comparison))
        })
    }

    pub(crate) fn prepare_paragraph_tabs(
        &self, preview: &Preview, scope: crate::agent_review::next_paragraph_style::NextStyleScope,
        tabs: jueony_editor_native::ParagraphTabs,
    ) -> Result<(usize, AgentReviewText), String> {
        self.stage_internal_review(|| {
            let target = preview.prepare_paragraph_tabs_review(scope, tabs).map_err(|error| error.to_string())?;
            let comparison = target.comparison();
            Ok((PendingDocumentEdit::ParagraphTabs(target), comparison))
        })
    }

    pub(crate) fn prepare_model_paragraph_tabs(
        &self, preview: &Preview, scope: crate::agent_review::next_paragraph_style::NextStyleScope,
        target: crate::agent_review::paragraph_tabs::ParagraphTabsReview,
    ) -> Result<(usize, AgentReviewText), String> {
        self.stage_internal_review(|| {
            preview.check_paragraph_tabs_review(scope, &target).map_err(|error| error.to_string())?;
            let comparison = target.comparison();
            Ok((PendingDocumentEdit::ParagraphTabs(target), comparison))
        })
    }

    pub(crate) fn prepare_numbering_clear(
        &self, preview: &Preview, scope: crate::agent_review::next_paragraph_style::NextStyleScope,
    ) -> Result<(usize, AgentReviewText), String> {
        self.stage_internal_review(|| {
            let target = preview.prepare_numbering_clear_review(scope).map_err(|error| error.to_string())?;
            let comparison = target.comparison();
            Ok((PendingDocumentEdit::NumberingClear(target), comparison))
        })
    }

    pub(crate) fn prepare_basic_list_create(
        &self, preview: &Preview, scope: crate::agent_review::next_paragraph_style::NextStyleScope,
        list: crate::agent_review::basic_list_create::BasicListCreation,
    ) -> Result<(usize, AgentReviewText), String> {
        self.stage_internal_review(|| {
            let target = preview.prepare_basic_list_create_review(scope, list).map_err(|error| error.to_string())?;
            let comparison = target.comparison();
            Ok((PendingDocumentEdit::BasicListCreate(target), comparison))
        })
    }

    pub(crate) fn stage_basic_list_create(
        &self, preview: &Preview, scope: crate::agent_review::next_paragraph_style::NextStyleScope,
        target: crate::agent_review::basic_list_create::BasicListCreateReview,
    ) -> Result<(usize, AgentReviewText), String> {
        self.stage_internal_review(|| {
            preview.check_basic_list_create_review(&target, scope).map_err(|error| error.to_string())?;
            let comparison = target.comparison();
            Ok((PendingDocumentEdit::BasicListCreate(target), comparison))
        })
    }

    pub(crate) fn prepare_numbering_clone(
        &self, preview: &Preview, scope: crate::agent_review::next_paragraph_style::NextStyleScope,
        target: crate::agent_review::numbering_clone::NumberingCloneReview,
    ) -> Result<(usize, AgentReviewText), String> {
        self.stage_internal_review(|| {
            preview.check_numbering_clone_review(&target, scope).map_err(|error| error.to_string())?;
            let comparison = target.comparison();
            Ok((PendingDocumentEdit::NumberingClone(target), comparison))
        })
    }

    pub(crate) fn prepare_header_footer_text(
        &self, preview: &Preview, tab: Option<crate::document_tabs::DocumentTabId>,
        target: crate::preview::HeaderFooterTextReview,
    ) -> Result<(usize, AgentReviewText), String> {
        self.stage_internal_review(|| {
            preview.check_header_footer_text_review(tab, &target)
                .map_err(|_| "확인한 머리말·꼬리말 위치나 문서가 바뀌었습니다.")?;
            let comparison = target.review_text();
            Ok((PendingDocumentEdit::HeaderFooterText(target), comparison))
        })
    }

    fn stage_internal_review(
        &self, propose: impl FnOnce() -> Result<(PendingDocumentEdit, AgentReviewText), String>,
    ) -> Result<(usize, AgentReviewText), String> {
        if self.has_request() || self.has_review() {
            return Err("이미 진행 중인 AI 요청이 있습니다.".into());
        }
        let (review, comparison) = propose()?;
        let id = self.stage_review(review).ok_or("AI 검토 요청을 시작할 수 없습니다.")?;
        Ok((id, comparison))
    }

    pub(crate) fn resolve_document_review(&self, id: usize, decision: Result<bool, String>) -> ReviewDecision {
        // The modal can pump messages that close the owner and cancel the review.
        if !self.is_review(id) {
            return ReviewDecision::Ignored;
        }
        let message = match decision {
            Ok(true) => match self.confirm_review(id) {
                Some(Ok(())) => return ReviewDecision::Queue,
                Some(Err(error)) => error.to_string(),
                None => return ReviewDecision::Ignored,
            },
            Ok(false) => "AI 제안 적용을 취소했습니다.".into(),
            Err(error) => error,
        };
        self.discard_document_review(id);
        ReviewDecision::Notice(message)
    }

    pub(crate) fn discard_document_review(&self, id: usize) {
        if self.is_review(id) {
            self.cancel_review();
        }
    }

    pub(crate) fn apply_document_review(
        &self, id: usize, preview: &RefCell<Preview>, tab: Option<u64>, blocked: impl FnOnce() -> bool,
        next_style_scope: impl FnOnce() -> Result<crate::agent_review::next_paragraph_style::NextStyleScope, String>,
        history_profile: impl FnOnce() -> Result<Option<std::path::PathBuf>, String>,
    ) -> ReviewApplication {
        let Some(review) = self.take_review(id) else { return ReviewApplication::Ignored };
        if blocked() {
            return ReviewApplication::Notice("열린 대화상자나 한글 입력 조합 때문에 AI 제안 적용을 취소했습니다.".into());
        }
        let mut preview = preview.borrow_mut();
        let before = preview.document_version();
        let history = match preview.file_path().map(|_| history_profile()) {
            None => Ok(None),
            Some(Ok(profile)) => match preview.capture_agent_history(profile.as_deref()) {
                Ok(history) => Ok(history),
                Err(message) => return ReviewApplication::Notice(message),
            },
            // The edit transaction still validates the approval and acquires its workspace lock.
            Some(Err(error)) => Err(error),
        };
        let mut unverified_read_range = false;
        let result = match review {
            PendingDocumentEdit::ReplaceBody(review) if !review.matches_citation_tab(tab) =>
                Err("인용으로 바꿀 문서 탭이 변경되었습니다.".into()),
            PendingDocumentEdit::ReplaceBody(review) => {
                if review.rewrite_scope().is_some() && next_style_scope().ok() != review.rewrite_scope() {
                    Err("확인한 업무나 문서 탭이 바뀌었습니다.".into())
                } else {
                    let approved = review.confirmed_read_range_edit().zip(tab).map(|((edit, origin), tab)| {
                        (tab, origin.clone(), edit.range.clone(), ReadRangeStamp::from_text(edit.before), ReadRangeStamp::from_text(edit.after))
                    });
                    preview.apply_agent_tool_review(review).map_err(|error| error.to_string()).map(|changed| {
                        if let Some((tab, origin, range, before_stamp, replacement)) = approved.filter(|_| changed) {
                            let applied = preview.document_version();
                            let actual = preview.applied_read_range_text(&range, replacement.bytes);
                            #[cfg(all(test, feature = "native-isolated-desktop-tests", feature = "model-loopback-tests"))]
                            let actual = if UNREADABLE_APPLIED_RANGE_REVIEW.get() == Some(id) {
                                UNREADABLE_APPLIED_RANGE_REVIEW.set(None);
                                None
                            } else {
                                actual
                            };
                            if let Some(applied_stamp) = actual
                                .map(ReadRangeStamp::from_text).filter(|actual| *actual == replacement)
                            {
                                self.read_range_receipt.replace(Some(ReadRangeReceipt {
                                    review_id: id, tab, origin, original: before, applied, range,
                                    before: before_stamp, after: applied_stamp,
                                }));
                            } else {
                                unverified_read_range = true;
                            }
                        }
                        changed
                    })
                }
            }
            PendingDocumentEdit::Bookmark(review) => preview.apply_agent_bookmark(review.approve()).map(|()| true).map_err(|error| error.to_string()),
            PendingDocumentEdit::DeleteBookmark(review) => preview.apply_agent_bookmark_delete(review.approve())
                .map(|()| true).map_err(|error| error.to_string()),
            PendingDocumentEdit::SplitPrimary(review) => preview.apply_agent_split_primary(review.approve())
                .map(|()| true).map_err(|error| error.to_string()),
            PendingDocumentEdit::RectangleMerge(captured, review) => {
                if tab != Some(captured) {
                    Err("확인한 표의 문서 탭이 바뀌었습니다.".into())
                } else {
                    preview.apply_agent_rectangle_merge(captured, review.approve())
                        .map(|()| true).map_err(|error| error.to_string())
                }
            }
            PendingDocumentEdit::RepeatTitles(captured, review) => {
                if tab != Some(captured) {
                    Err("확인한 표의 문서 탭이 바뀌었습니다.".into())
                } else {
                    preview.apply_agent_repeat_titles(captured, review.approve())
                        .map(|()| true).map_err(|error| error.to_string())
                }
            }
            PendingDocumentEdit::TableGeometry(captured, review) => {
                if tab != Some(captured) {
                    Err("확인한 표의 문서 탭이 바뀌었습니다.".into())
                } else {
                    preview.apply_agent_table_geometry(captured, review.approve())
                        .map(|()| true).map_err(|error| error.to_string())
                }
            }
            PendingDocumentEdit::TablePageBreak(captured, review) => {
                if tab != Some(captured) {
                    Err("확인한 표의 문서 탭이 바뀌었습니다.".into())
                } else {
                    preview.apply_agent_table_page_break(captured, review.respond(true).unwrap())
                        .map(|()| true).map_err(|error| error.to_string())
                }
            }
            PendingDocumentEdit::SectionMerge(captured, review) => {
                if tab != Some(captured) {
                    Err("확인한 구역의 문서 탭이 바뀌었습니다.".into())
                } else {
                    preview.apply_agent_section_merge(captured, review)
                        .map(|()| true).map_err(|error| error.to_string())
                }
            }
            PendingDocumentEdit::JoinTables(review) => preview.apply_agent_join_tables(review.approve(), tab).map(|()| true)
                .map_err(|error| error.to_string()),
            PendingDocumentEdit::SolidBackground(original_tab, target) => {
                if tab != original_tab || !preview.check_agent_solid_background(&target) {
                    Err("확인한 단색 배경 구역이나 문서가 바뀌었습니다.".into())
                } else {
                    preview.apply_agent_solid_background(target.respond(true).unwrap())
                        .map(|()| true).map_err(|error| format!("{error:?}"))
                }
            }
            PendingDocumentEdit::HeaderFooterText(target) => preview
                .apply_header_footer_text_review(tab.and_then(crate::document_tabs::DocumentTabId::new), target.respond(true).unwrap())
                .map_err(|error| format!("{error:?}")),
            PendingDocumentEdit::HeaderFooterBold(target) => preview
                .apply_header_footer_bold_review(tab.and_then(crate::document_tabs::DocumentTabId::new), target.respond(true).unwrap())
                .map_err(|error| format!("{error:?}")),
            PendingDocumentEdit::HeaderFooterCreation(target) => preview
                .apply_header_footer_creation(tab.and_then(crate::document_tabs::DocumentTabId::new), target.respond(true).unwrap())
                .map(|()| true).map_err(story_creation_error),
            PendingDocumentEdit::HeaderFooterDeletion(target) => preview
                .apply_header_footer_deletion(tab.and_then(crate::document_tabs::DocumentTabId::new), target.respond(true).unwrap())
                .map(|()| true).map_err(|_| "확인한 머리말·꼬리말이 바뀌었거나 이 정의를 삭제할 수 없습니다.".into()),
            PendingDocumentEdit::HeaderFooterAlignment(original_tab, target) => {
                if tab != original_tab {
                    Err("확인한 머리말·꼬리말 탭이 바뀌었습니다.".into())
                } else {
                    preview.apply_header_footer_alignment_review(target.respond(true).unwrap())
                        .map_err(|error| format!("{error:?}"))
                }
            }
            PendingDocumentEdit::MasterLine(original_tab, target) => {
                if tab != original_tab || !preview.check_agent_master_line(&target) {
                    Err("확인한 바탕쪽 구역이나 문서가 바뀌었습니다.".into())
                } else {
                    preview.apply_agent_master_line(target.respond(true).unwrap())
                        .map(|()| true).map_err(|error| format!("{error:?}"))
                }
            }
            PendingDocumentEdit::StoredSum(target) => preview.apply_agent_stored_sum(tab, target)
                .map_err(|error| error.to_string()),
            PendingDocumentEdit::FormulaFill(target) => preview.apply_agent_formula_fill(tab, target)
                .map_err(|error| error.to_string()),
            PendingDocumentEdit::MonthFill(target) => preview.apply_agent_month_fill(tab, target)
                .map_err(|error| error.to_string()),
            PendingDocumentEdit::SectionTabs(target) => preview.apply_agent_section_tabs(tab, target)
                .map_err(|error| error.to_string()),
            PendingDocumentEdit::PositionedNestedCaption(review) => next_style_scope().and_then(|scope| {
                preview.apply_agent_positioned_nested_caption(scope, review).map_err(|error| error.to_string())
            }),
            PendingDocumentEdit::NestedCellText(review) => next_style_scope().and_then(|scope| {
                preview.apply_agent_nested_cell_text(scope, review).map_err(|error| error.to_string())
            }),
            PendingDocumentEdit::NestedSpan(review) => next_style_scope().and_then(|scope| {
                preview.apply_agent_nested_span(scope, review).map_err(|error| error.to_string())
            }),
            PendingDocumentEdit::TableRowSplit(review) => next_style_scope().and_then(|scope| {
                preview.apply_agent_table_row_split(scope, review).map_err(|error| error.to_string())
            }),
            PendingDocumentEdit::SectionColumns(review) => preview.apply_agent_section_columns(tab, review)
                .map_err(|error| error.to_string()),
            PendingDocumentEdit::SectionPaper(target) => preview.apply_agent_section_paper(tab, target)
                .map_err(|error| error.to_string()),
            PendingDocumentEdit::SectionLayout(target) => preview.apply_agent_section_layout(tab, target)
                .map_err(|error| error.to_string()),
            PendingDocumentEdit::SectionBreak(target) => preview.apply_agent_section_break(tab, target)
                .map_err(|error| error.to_string()),
            PendingDocumentEdit::PageHide(target) => preview.apply_agent_page_hide(tab, target)
                .map_err(|error| error.to_string()),
            PendingDocumentEdit::LineNumbers(target) => preview.apply_agent_line_numbers(tab, target)
                .map_err(|error| error.to_string()),
            PendingDocumentEdit::NextStyle(target) => next_style_scope()
                .and_then(|scope| preview.apply_next_style_review(target, scope).map_err(|error| error.to_string()))
                .map(|()| true),
            PendingDocumentEdit::BodyWeight(target) => next_style_scope()
                .and_then(|scope| preview.apply_body_weight_review(scope, target).map_err(|error| error.to_string()))
                .map(|()| true),
            PendingDocumentEdit::BodyParagraphFormat(target) => next_style_scope()
                .and_then(|scope| preview.apply_body_paragraph_format_review(scope, target).map_err(|error| error.to_string()))
                .map(|()| true),
            PendingDocumentEdit::ApplyStyle(target) => next_style_scope()
                .and_then(|scope| preview.apply_reviewed_paragraph_style(target, scope).map_err(|error| error.to_string()))
                .map(|()| true),
            PendingDocumentEdit::BlankTable(captured_tab, target) => {
                if tab != Some(captured_tab) {
                    Err("확인한 문서 탭이 바뀌었습니다.".into())
                } else {
                    preview.apply_agent_blank_table(target).map_err(|error| error.to_string())
                }
            }
            PendingDocumentEdit::BodyParagraphInsert(captured_scope, target) => next_style_scope()
                .and_then(|scope| {
                    if scope != captured_scope {
                        return Err("확인한 업무나 문서 탭이 바뀌었습니다.".into());
                    }
                    preview.apply_agent_body_insert(target).map_err(|error| error.to_string())
                }),
            PendingDocumentEdit::StyleCreate(target) => tab.and_then(crate::document_tabs::DocumentTabId::new)
                .ok_or_else(|| "현재 문서 탭이 없습니다.".to_owned())
                .and_then(|tab| preview.apply_style_creation(tab, target).map_err(|error| error.to_string()))
                .map(|()| true),
            PendingDocumentEdit::Outline(target) => next_style_scope()
                .and_then(|scope| preview.apply_outline_review(target, scope).map_err(|error| error.to_string()))
                .map(|()| true),
            PendingDocumentEdit::ParagraphDecoration(target) => next_style_scope()
                .and_then(|scope| preview.apply_paragraph_decoration_review(target, scope).map_err(|error| error.to_string()))
                .map(|()| true),
            PendingDocumentEdit::ParagraphTabs(target) => next_style_scope()
                .and_then(|scope| preview.apply_paragraph_tabs_review(target, scope).map_err(|error| error.to_string()))
                .map(|()| true),
            PendingDocumentEdit::NumberingClear(target) => next_style_scope()
                .and_then(|scope| preview.apply_numbering_clear_review(target, scope).map_err(|error| error.to_string()))
                .map(|()| true),
            PendingDocumentEdit::BasicListCreate(target) => next_style_scope()
                .and_then(|scope| preview.apply_basic_list_create_review(target, scope).map_err(|error| error.to_string()))
                .map(|()| true),
            PendingDocumentEdit::NumberingClone(target) => next_style_scope()
                .and_then(|scope| preview.apply_numbering_clone_review(target, scope).map_err(|error| error.to_string()))
                .map(|()| true),
            PendingDocumentEdit::StyleRename(target) => tab.and_then(crate::document_tabs::DocumentTabId::new)
                .ok_or_else(|| "현재 문서 탭이 없습니다.".to_owned())
                .and_then(|tab| preview.apply_reviewed_style_rename(tab, target.approve_fixed()).map_err(|error| error.to_string()))
                .map(|()| true),
            // N012 rechecks the tab and workspace like the other NR-11 reviews.
            PendingDocumentEdit::CharacterStyleDefinition(review) => next_style_scope()
                .and_then(|scope| preview.apply_character_style_definition(scope, review.approve()).map_err(|error| error.to_string()))
                .map(|()| true),
            PendingDocumentEdit::StyleImport(review) => next_style_scope()
                .and_then(|scope| preview.apply_style_import(review.approve(), scope).map_err(|error| error.to_string()))
                .map(|()| true),
            // A direct application that fails after the import leaves the import, which its own
            // Undo step takes back; the notice says so.
            PendingDocumentEdit::GalleryImport(review) => next_style_scope()
                .and_then(|scope| {
                    let applied = preview.apply_gallery_import(review.approve(), scope);
                    applied.map_err(|error| if preview.is_current_version(before) {
                        error.to_string()
                    } else {
                        format!("기관 스타일은 가져왔지만 문단에 바로 적용하지 못했습니다. {error}")
                    })
                })
                .map(|()| true),
            PendingDocumentEdit::StyleOrder(review) => next_style_scope()
                .and_then(|scope| preview.apply_style_order(review.approve(), scope).map_err(|error| error.to_string()))
                .map(|()| true),
            // The window takes a confirmed reassignment before this point; nothing here edits.
            PendingDocumentEdit::StyleShortcut(_) => Err("번호키 재할당은 문서 편집이 아니어서 창에서 적용합니다.".to_owned()),
            PendingDocumentEdit::Subdivision(review) => preview.apply_agent_subdivision(review.approve())
                .map(|()| true).map_err(|error| error.to_string()),
            PendingDocumentEdit::SimpleCellText(review) => tab.ok_or_else(|| "현재 문서 탭이 없습니다.".to_owned())
                .and_then(|tab| preview.apply_simple_cell_text(tab, review).map_err(|error| error.to_string()))
                .map(|()| true),
            PendingDocumentEdit::ReplacePrimary(review) => preview.apply_agent_replace_primary(review.approve())
                .map(|()| true).map_err(|error| error.to_string()),
        };
        match result {
            Ok(true) => {
                let history_failed = !preview.is_current_version(before) && match history {
                    Ok(Some(history)) => preview.record_agent_history(history).is_err(),
                    Ok(None) => false,
                    Err(_) => true,
                };
                if unverified_read_range {
                    ReviewApplication::ChangedWithUnverifiedReadRange { history_failed }
                } else if history_failed {
                    ReviewApplication::ChangedWithHistoryError
                } else {
                    ReviewApplication::Changed
                }
            }
            Ok(false) => ReviewApplication::Unchanged,
            Err(error) => ReviewApplication::Notice(error),
        }
    }
}
