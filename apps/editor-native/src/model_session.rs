use std::cell::RefCell;
use std::sync::atomic::{AtomicUsize, Ordering};

use jueony_editor_native::model_runtime::{Cancellation, ModelFailure};

use crate::agent_review::{AgentToolPortError, BookmarkReview, DeleteBookmarkReview, ReplacePrimaryReview, SplitPrimaryReview, WindowAgentReview};
use crate::chat_record::ChatRecording;
use crate::model_job::{CandidateReviewEnd, CandidateRunSummary, ModelJob, ModelOutput, ProviderCallReceipt};

// Window-local timers use low, fixed IDs. Request and review IDs are never reused.
static NEXT_ID: AtomicUsize = AtomicUsize::new(0x1_0000);

#[derive(Default)]
pub(crate) struct ModelSession {
    request: RefCell<Option<PendingRequest>>,
    last_candidate_summary: RefCell<Option<(usize, CandidateRunSummary)>>,
    review: RefCell<Option<PendingReview>>,
    pub(super) read_range_receipt: RefCell<Option<ReadRangeReceipt>>,
}

/// The last verified read-range edit in this window. Cancellation only revokes pending reviews.
pub(crate) struct ReadRangeReceipt {
    pub(crate) review_id: usize,
    pub(crate) tab: u64,
    pub(crate) origin: crate::agent_review::ReadRangeEditOrigin,
    pub(crate) original: jueony_editor_native::DocumentVersion,
    pub(crate) applied: jueony_editor_native::DocumentVersion,
    pub(crate) range: jueony_editor_native::TextRange,
    pub(crate) before: ReadRangeStamp,
    pub(crate) after: ReadRangeStamp,
}

#[derive(PartialEq, Eq)]
pub(crate) struct ReadRangeStamp {
    pub(crate) bytes: usize,
    pub(crate) characters: usize,
    pub(crate) sha256: [u8; 32],
}

impl ReadRangeStamp {
    pub(crate) fn from_text(text: &str) -> Self {
        use sha2::{Digest, Sha256};
        Self { bytes: text.len(), characters: text.chars().count(), sha256: Sha256::digest(text.as_bytes()).into() }
    }
}

struct PendingRequest {
    source: Option<crate::reference_approval::ResponseSource>,
    id: usize,
    worker: ModelJob,
    edit: Option<WindowAgentReview>,
    recording: Option<ChatRecording>,
}

struct PendingReview {
    id: usize,
    review: PendingDocumentEdit,
    confirmed: bool,
}

pub(crate) enum PendingDocumentEdit {
    ReplaceBody(WindowAgentReview),
    Bookmark(BookmarkReview),
    DeleteBookmark(DeleteBookmarkReview),
    SplitPrimary(SplitPrimaryReview),
    SimpleCellText(crate::agent_review::SimpleCellTextReview),
    ReplacePrimary(ReplacePrimaryReview),
    RectangleMerge(u64, crate::agent_review::RectangleMergeReview),
    RepeatTitles(u64, crate::agent_review::agent_repeat_titles::RepeatTitlesReview),
    TableGeometry(u64, crate::agent_review::agent_table_geometry::TableGeometryReview),
    TablePageBreak(u64, crate::agent_review::agent_table_page_break::PageBreakReview),
    JoinTables(crate::agent_review::JoinTablesReview),
    Subdivision(crate::agent_review::SubdivisionReview),
    FormulaFill(crate::preview::formula_fill_agent::FormulaFillReview),
    StoredSum(crate::preview::table_calculation::StoredSumReview),
    MonthFill(crate::preview::month_fill_agent::MonthFillTarget),
    SectionTabs(crate::agent_review::section_tabs::SectionTabsTarget),
    SectionPaper(crate::agent_review::section_paper::SectionPaperTarget),
    SectionLayout(crate::agent_review::section_layout::SectionLayoutTarget),
    SectionMerge(u64, crate::agent_review::section_merge::SectionMergeReview),
    PageHide(crate::agent_review::PageHideTarget),
    PositionedNestedCaption(crate::preview::nested_table_read::PositionedNestedCaptionReview),
    NestedCellText(crate::preview::nested_table_read::NestedCellTextReview),
    NestedSpan(crate::preview::nested_table_read::NestedSpanReview),
    TableRowSplit(crate::preview::table_cell_size::TableRowSplitReview),
    SectionColumns(crate::preview::SectionColumnsReview),
    SectionBreak(crate::agent_review::SectionBreakTarget),
    LineNumbers(crate::agent_review::LineNumberTarget),
    SolidBackground(Option<u64>, crate::preview::SolidBackgroundAgentReview),
    MasterLine(Option<u64>, crate::preview::MasterLineAgentReview),
    HeaderFooterAlignment(Option<u64>, crate::preview::HeaderFooterAlignmentReview),
    HeaderFooterBold(crate::preview::HeaderFooterBoldReview),
    HeaderFooterCreation(crate::preview::HeaderFooterCreationReview),
    HeaderFooterDeletion(crate::preview::HeaderFooterDeletionReview),
    HeaderFooterText(crate::preview::HeaderFooterTextReview),
    StyleRename(crate::agent_review::style_rename::RenameReview),
    BlankTable(u64, crate::agent_review::blank_table::BlankTableReview),
    BodyParagraphInsert(crate::agent_review::next_paragraph_style::NextStyleScope, crate::agent_review::body_paragraph_insert::BodyParagraphInsertReview),
    StyleCreate(crate::agent_review::style_create::CreateStyleReview),
    NextStyle(crate::agent_review::next_paragraph_style::NextStyleReview),
    BodyWeight(crate::agent_review::body_weight::BodyWeightReview),
    BodyParagraphFormat(crate::agent_review::body_paragraph_format::BodyParagraphFormatReview),
    ApplyStyle(crate::agent_review::style_apply::ApplyStyleReview),
    Outline(crate::agent_review::paragraph_outline::OutlineReview),
    NumberingClear(crate::agent_review::numbering_clear::NumberingClearReview),
    ParagraphTabs(crate::agent_review::paragraph_tabs::ParagraphTabsReview),
    ParagraphDecoration(crate::agent_review::paragraph_decoration::ParagraphDecorationReview),
    BasicListCreate(crate::agent_review::basic_list_create::BasicListCreateReview),
    NumberingClone(crate::agent_review::numbering_clone::NumberingCloneReview),
    /// N012: a named character style definition change, applied to every linked range at once.
    CharacterStyleDefinition(crate::agent_review::character_style_definition::CharacterStyleDefinitionReview),
    /// N011: one paragraph style imported from a source document the user chose.
    StyleImport(crate::agent_review::style_import::StyleImportReview),
    /// N013: one entry of an institution style gallery profile imported into this document.
    GalleryImport(crate::agent_review::gallery_import::GalleryImportReview),
    /// N013: one paragraph style moved one place up or down in this document's style list.
    StyleOrder(crate::agent_review::style_order::StyleOrderReview),
    /// N013: one user style number key reassigned. Not a document edit: the window applies it.
    StyleShortcut(crate::agent_review::style_shortcut::StyleShortcutReview),
}

pub(crate) struct ModelCompletion {
    pub(crate) provider_receipt: Option<ProviderCallReceipt>,
    pub(crate) source: Option<crate::reference_approval::ResponseSource>,
    pub(crate) candidate_invalidated: bool,
    pub(crate) result: std::thread::Result<Result<ModelOutput, ModelFailure>>,
    pub(crate) cancellation: Cancellation,
    pub(crate) edit: Option<WindowAgentReview>,
    pub(crate) recording: Option<ChatRecording>,
}

#[cfg(all(test, feature = "native-isolated-desktop-tests"))]
pub(crate) struct TestWorker {
    pub(crate) id: usize,
    pub(crate) finished: bool,
    pub(crate) cancellation: Cancellation,
}

impl ModelSession {
    pub(crate) fn has_request(&self) -> bool { self.request.borrow().is_some() }

    pub(crate) fn has_review(&self) -> bool { self.review.borrow().is_some() }


    pub(crate) fn start(
        &self, edit: Option<WindowAgentReview>, recording: Option<ChatRecording>,
        launch: impl FnOnce(usize) -> Result<ModelJob, &'static str>,
    ) -> Result<(), &'static str> {
        self.start_with_source(edit, recording, None, launch)
    }

    pub(crate) fn start_with_source(
        &self, edit: Option<WindowAgentReview>, recording: Option<ChatRecording>,
        source: Option<crate::reference_approval::ResponseSource>,
        launch: impl FnOnce(usize) -> Result<ModelJob, &'static str>,
    ) -> Result<(), &'static str> {
        let mut slot = self.request.borrow_mut();
        if slot.is_some() || self.has_review() {
            return Err("이미 진행 중인 AI 요청이 있습니다.");
        }
        let id = next_id().ok_or("AI 요청 작업을 시작할 수 없습니다.")?;
        let worker = launch(id)?;
        self.last_candidate_summary.replace(None);
        *slot = Some(PendingRequest { id, worker, edit, recording, source });
        Ok(())
    }

    pub(crate) fn cancel_request(&self) -> bool {
        let Ok(slot) = self.request.try_borrow() else { return false };
        let Some(request) = slot.as_ref() else { return false };
        request.worker.cancel();
        true
    }

    /// Retires the request when its window is destroyed. A queued timer can no longer complete it.
    pub(crate) fn retire_request(&self) -> Option<usize> {
        let request = self.request.borrow_mut().take()?;
        request.worker.cancel();
        Some(request.id)
    }

    pub(crate) fn finish_current(&self, id: usize) -> Option<ModelCompletion> {
        let mut slot = self.request.borrow_mut();
        let ready = slot.as_ref().is_some_and(|request| request.id == id && request.worker.is_finished());
        if !ready {
            return None;
        }
        let PendingRequest { worker, edit, recording, source, .. } = slot.take()?;
        drop(slot);
        let cancellation = worker.cancellation();
        let candidate_invalidated = worker.candidate_invalidated();
        self.last_candidate_summary.replace(worker.candidate_summary().map(|summary| (id, summary)));
        let (result, provider_receipt) = worker.finish_with_provider_receipt();
        Some(ModelCompletion { result, provider_receipt, cancellation, edit, recording, source, candidate_invalidated })
    }

    pub(crate) fn candidate_summary(&self, id: usize) -> Option<CandidateRunSummary> {
        if let Some(request) = self.request.borrow().as_ref() {
            return (request.id == id && !request.worker.cancellation().is_cancelled())
                .then(|| request.worker.candidate_summary()).flatten();
        }
        self.last_candidate_summary.borrow().as_ref()
            .filter(|(last_id, _)| *last_id == id).map(|(_, summary)| summary.clone())
    }

    pub(crate) fn finish_candidate_review(&self, id: usize, end: CandidateReviewEnd) {
        if let Some((stored, summary)) = self.last_candidate_summary.borrow_mut().as_mut() {
            if *stored == id { summary.review = Some(end); }
        }
    }

    pub(crate) fn stop_candidate_for_workspace_change(&self) {
        self.last_candidate_summary.replace(None);
        if let Some(request) = self.request.borrow().as_ref() {
            if request.worker.has_bound_selection() { request.worker.cancel(); }
        }
    }

    pub(crate) fn check_candidate_dispatch(
        &self, id: Option<usize>, validate: impl FnOnce(Option<u64>, &WindowAgentReview) -> Option<bool>,
    ) {
        let Ok(slot) = self.request.try_borrow() else { return };
        if let Some(request) = slot.as_ref().filter(|request| id.is_none_or(|id| request.id == id)) {
            request.worker.check_candidate_dispatch(id.is_some(), |tab| request.edit.as_ref().and_then(|edit| validate(tab, edit)));
        }
    }

    pub(crate) fn stage_review(&self, review: PendingDocumentEdit) -> Option<usize> {
        let mut slot = self.review.borrow_mut();
        if slot.is_some() {
            return None;
        }
        let id = next_id()?;
        *slot = Some(PendingReview { id, review, confirmed: false });
        Some(id)
    }

    pub(crate) fn is_review(&self, id: usize) -> bool {
        self.review.borrow().as_ref().is_some_and(|pending| pending.id == id)
    }

    /// The document structure the staged review changes, for the approval window's structure list.
    #[allow(dead_code)] // Kept for callers that only need the kind.
    pub(crate) fn review_structure_kind(&self, id: usize) -> Option<crate::review_structure::StructureKind> {
        let slot = self.review.borrow();
        let pending = slot.as_ref().filter(|pending| pending.id == id)?;
        pending.review.structure_kind()
    }

    /// The units the staged review's producer typed, or else its kind, for the structure list.
    pub(crate) fn review_outline(&self, id: usize) -> crate::review_structure::StructureSource {
        use crate::review_structure::StructureSource;
        let slot = self.review.borrow();
        let Some(pending) = slot.as_ref().filter(|pending| pending.id == id) else {
            return StructureSource::Derived(None);
        };
        pending.review.structure_units()
            .map_or_else(|| StructureSource::Derived(pending.review.structure_kind()), StructureSource::Typed)
    }

    pub(crate) fn confirmed_subdivision_scope(
        &self, id: usize,
    ) -> Option<crate::agent_review::agent_cell_subdivision::SubdivisionScope> {
        let slot = self.review.borrow();
        let pending = slot.as_ref().filter(|pending| pending.id == id && pending.confirmed)?;
        match &pending.review {
            PendingDocumentEdit::Subdivision(review) => review.scope().cloned(),
            _ => None,
        }
    }

    pub(crate) fn confirm_review(&self, id: usize) -> Option<Result<(), AgentToolPortError>> {
        let mut slot = self.review.borrow_mut();
        let pending = slot.as_mut().filter(|pending| pending.id == id)?;
        let result = match &mut pending.review {
            PendingDocumentEdit::ReplaceBody(review) => review.confirm(),
            PendingDocumentEdit::Bookmark(_) | PendingDocumentEdit::DeleteBookmark(_)
            | PendingDocumentEdit::SplitPrimary(_) | PendingDocumentEdit::ReplacePrimary(_) | PendingDocumentEdit::SimpleCellText(_)
            | PendingDocumentEdit::RectangleMerge(..)
            | PendingDocumentEdit::BlankTable(..)
            | PendingDocumentEdit::BodyParagraphInsert(..)
            | PendingDocumentEdit::RepeatTitles(..)
            | PendingDocumentEdit::TableGeometry(..)
            | PendingDocumentEdit::TablePageBreak(..)
            | PendingDocumentEdit::HeaderFooterCreation(_)
            | PendingDocumentEdit::HeaderFooterDeletion(_)
            | PendingDocumentEdit::SectionMerge(..)
            | PendingDocumentEdit::JoinTables(_)
            | PendingDocumentEdit::FormulaFill(_) | PendingDocumentEdit::StoredSum(_) | PendingDocumentEdit::MonthFill(_) | PendingDocumentEdit::SectionTabs(_) | PendingDocumentEdit::SectionPaper(_) | PendingDocumentEdit::SectionLayout(_) | PendingDocumentEdit::SectionColumns(_) | PendingDocumentEdit::PositionedNestedCaption(_) | PendingDocumentEdit::TableRowSplit(_) | PendingDocumentEdit::PageHide(_) | PendingDocumentEdit::SectionBreak(_) | PendingDocumentEdit::Subdivision(_) | PendingDocumentEdit::LineNumbers(_) | PendingDocumentEdit::SolidBackground(..) | PendingDocumentEdit::MasterLine(..) | PendingDocumentEdit::HeaderFooterAlignment(..) | PendingDocumentEdit::HeaderFooterBold(_) | PendingDocumentEdit::HeaderFooterText(_) | PendingDocumentEdit::StyleCreate(_) | PendingDocumentEdit::StyleRename(_) | PendingDocumentEdit::NextStyle(_) | PendingDocumentEdit::ApplyStyle(_) | PendingDocumentEdit::BodyWeight(_) | PendingDocumentEdit::BodyParagraphFormat(_) | PendingDocumentEdit::Outline(_) | PendingDocumentEdit::NumberingClear(_) | PendingDocumentEdit::ParagraphTabs(_) | PendingDocumentEdit::ParagraphDecoration(_) | PendingDocumentEdit::BasicListCreate(_) | PendingDocumentEdit::NumberingClone(_) | PendingDocumentEdit::CharacterStyleDefinition(_)
            | PendingDocumentEdit::NestedCellText(_) | PendingDocumentEdit::NestedSpan(_) | PendingDocumentEdit::StyleImport(_) | PendingDocumentEdit::GalleryImport(_)
            | PendingDocumentEdit::StyleOrder(_) | PendingDocumentEdit::StyleShortcut(_) => Ok(()),
        };
        Some(result.map(|()| pending.confirmed = true))
    }

    pub(crate) fn cancel_review(&self) {
        if let Some(PendingReview { review: PendingDocumentEdit::ReplaceBody(mut review), .. }) =
            self.review.borrow_mut().take()
        {
            review.cancel();
        }
    }

    pub(crate) fn confirmed_table_edit_workspace(&self, id: usize)
        -> Option<crate::window::window_agent_review::RepeatedRowWorkspace>
    {
        let slot = self.review.borrow();
        let pending = slot.as_ref().filter(|pending| pending.id == id && pending.confirmed)?;
        match &pending.review {
            PendingDocumentEdit::MonthFill(target) => Some(target.workspace.clone()),
            PendingDocumentEdit::FormulaFill(target) => Some(target.workspace.clone()),
            PendingDocumentEdit::StoredSum(target) => Some(target.workspace.clone()),
            PendingDocumentEdit::SectionMerge(_, review) => review.workspace().cloned(),
            PendingDocumentEdit::HeaderFooterCreation(review) => review.workspace().cloned(),
            PendingDocumentEdit::HeaderFooterDeletion(review) => review.workspace().cloned(),
            PendingDocumentEdit::SimpleCellText(review) => review.workspace().cloned(),
            _ => None,
        }
    }

    pub(crate) fn take_review(&self, id: usize) -> Option<PendingDocumentEdit> {
        let mut slot = self.review.borrow_mut();
        if !slot.as_ref().is_some_and(|pending| pending.id == id && pending.confirmed) {
            return None;
        }
        slot.take().map(|pending| pending.review)
    }

    pub(crate) fn take_confirmed_hwp_sum_copy(&self, id: usize) -> Option<crate::preview::table_calculation::StoredSumReview> {
        let mut slot = self.review.borrow_mut();
        let pending = slot.as_ref().filter(|pending| pending.id == id && pending.confirmed)?;
        if !matches!(&pending.review, PendingDocumentEdit::StoredSum(review) if review.saves_hwp_copy()) {
            return None;
        }
        let PendingDocumentEdit::StoredSum(review) = slot.take()?.review else { return None };
        Some(review)
    }

    /// N013: a confirmed number key reassignment, which the window applies to its keys.
    pub(crate) fn take_confirmed_style_shortcut(&self, id: usize) -> Option<crate::agent_review::style_shortcut::StyleShortcutReview> {
        let mut slot = self.review.borrow_mut();
        let pending = slot.as_ref().filter(|pending| pending.id == id && pending.confirmed)?;
        if !matches!(&pending.review, PendingDocumentEdit::StyleShortcut(_)) {
            return None;
        }
        let PendingDocumentEdit::StyleShortcut(review) = slot.take()?.review else { return None };
        Some(review)
    }

    #[cfg(all(test, feature = "native-isolated-desktop-tests"))]
    pub(crate) fn test_worker(&self) -> Option<TestWorker> {
        self.request.borrow().as_ref().map(|pending| TestWorker {
            id: pending.id,
            finished: pending.worker.is_finished(),
            cancellation: pending.worker.cancellation(),
        })
    }

    #[cfg(all(test, feature = "native-isolated-desktop-tests"))]
    pub(crate) fn take_test_worker(&self) -> Option<(usize, ModelJob)> {
        self.request.borrow_mut().take().map(|pending| (pending.id, pending.worker))
    }
}

fn next_id() -> Option<usize> {
    NEXT_ID.fetch_update(Ordering::Relaxed, Ordering::Relaxed, |id| id.checked_add(1)).ok()
}
