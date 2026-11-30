//! N031 — the live body selection as the scope of an agent run.
//!
//! `selected_bytes` keeps describing a selection inside the caret's paragraph for every other
//! command. The agent run reads the whole body span instead and cuts it at paragraph breaks
//! (`agent_scope::span_ranges`), with the same limits the run enforces.

use std::ops::Range;

use super::{HeaderFooterSelection, Preview};
use crate::agent_review::{AgentEditError, SimpleCellTextTarget, WindowAgentReview, document_error};
use jueony_editor_native::{
    CellParagraph, DocumentError, DocumentVersion, HeaderFooterAddress, HeaderFooterKind, TextRange,
    agent_scope::{SpanError, span_ranges},
};

/// N031 5차: the focused direct-cell selection as the story of an agent run. The target is the
/// one the regular cell text review (`SimpleCellTextTarget`) captures and later applies.
pub(crate) struct CellStoryCapture {
    pub(crate) target: SimpleCellTextTarget,
    pub(crate) cell: CellParagraph,
    pub(crate) page: u32,
    pub(crate) bytes: Range<usize>,
    /// The whole cell paragraph at `version`; only `bytes` of it is ever readable by the run.
    pub(crate) paragraph: String,
    pub(crate) version: DocumentVersion,
}

/// N031 5차: a direct, all-pages, single-line header or footer as the story of an agent run.
/// The target is the one the regular header/footer text review captures and later applies.
pub(crate) struct HeaderFooterStoryCapture {
    pub(crate) selection: HeaderFooterSelection,
    pub(crate) kind: HeaderFooterKind,
    pub(crate) address: HeaderFooterAddress,
    pub(crate) page: u32,
    pub(crate) text: String,
    pub(crate) version: DocumentVersion,
}

impl Preview {
    /// The body selection as one range per paragraph with selected characters, in document order.
    pub(crate) fn agent_selection_ranges(&self) -> Result<Vec<TextRange>, SpanError> {
        // Typing goes to a focused cell, text box or merged cell, not to the body selection
        // behind it. The run's protocol addresses body paragraphs only, so these are refused.
        if self.cell_focus.is_some() || self.cell_view_active() || self.text_box_focus.is_some()
            || self.cell_text_box_focus.is_some() || self.merged_cell.is_some()
        {
            return Err(SpanError::OtherStory);
        }
        let span = self.selection.span(self.caret).map_err(|_| SpanError::InvalidSpan)?
            .ok_or(SpanError::InvalidSpan)?;
        span_ranges(&self.editor, self.version, span.start, span.end)
    }

    /// The review an agent run is bound to: the selected range, or every range of a selection
    /// across paragraphs. The message is for the notice bar.
    pub(crate) fn capture_agent_scope_review(&self) -> Result<WindowAgentReview, String> {
        let ranges = self.agent_selection_ranges().map_err(|error| error.describe().to_owned())?;
        WindowAgentReview::capture_scope(&self.editor, self.version, &ranges).map_err(|error| error.to_string())
    }

    /// Whether the live selection still cuts into exactly the ranges of a span review.
    pub(super) fn matches_agent_span(&self, review: &WindowAgentReview) -> bool {
        self.agent_selection_ranges().is_ok_and(|ranges| review.matches_ranges(&self.editor, &ranges))
    }

    /// The selection `WindowAgentReview::apply` compares with the review. A span review stands
    /// for its whole span, so its first range is passed only while the live span is unchanged.
    pub(super) fn agent_review_apply_selection(&self, review: &WindowAgentReview) -> Option<TextRange> {
        if review.spans_paragraphs() {
            return self.matches_agent_span(review).then(|| review.selection().clone());
        }
        self.agent_selection().ok().flatten()
    }

    /// Whether a run should start from the focused direct cell instead of the body.
    pub(crate) fn agent_cell_focus(&self) -> bool {
        self.cell_focus.is_some() && !self.cell_view_active()
    }

    /// Whether the body holds a collapsed caret and nothing else — the state the header/footer
    /// review starts from.
    pub(crate) fn agent_body_caret_only(&self) -> bool {
        self.body_insertion().is_ok()
    }

    pub(crate) fn capture_agent_cell_story(&self, tab: u64) -> Result<CellStoryCapture, AgentEditError> {
        let (page, range) = self.simple_cell_text_selection()?;
        let (target, _excerpt) = self.capture_simple_cell_text(tab)?;
        let paragraph = self.editor.cell_paragraph(self.version, range.paragraph).map_err(document_error)?.to_owned();
        Ok(CellStoryCapture { target, cell: range.paragraph, page, bytes: range.bytes, paragraph, version: self.version })
    }

    /// The live text of a direct cell paragraph, for a story run's read-back.
    pub(crate) fn agent_cell_text(&self, cell: CellParagraph) -> Option<&str> {
        self.editor.cell_paragraph(self.version, cell).ok()
    }

    pub(crate) fn capture_agent_header_footer_story(
        &self, kind: HeaderFooterKind,
    ) -> Result<HeaderFooterStoryCapture, DocumentError> {
        let selection = self.capture_header_footer_text_target(kind)?;
        Ok(HeaderFooterStoryCapture {
            kind, address: selection.address, page: selection.page, text: selection.original.clone(),
            version: selection.version, selection,
        })
    }

    /// Whether a captured header/footer is still the live one: same editor, revision, page, body
    /// caret, declaration and text.
    pub(crate) fn agent_header_footer_is_current(&self, selection: &HeaderFooterSelection) -> bool {
        self.verify_header_footer_selection(selection, true).is_ok()
    }

    /// The live text of a header or footer, for a story run's read-back.
    pub(crate) fn agent_header_footer_text(&self, address: HeaderFooterAddress) -> Option<&str> {
        self.editor.header_footer_text(self.version, address).ok()
    }

    /// The exact text of each approved range, with its address, for the local read approval.
    pub(crate) fn describe_agent_scope(&self, review: &WindowAgentReview) -> Option<String> {
        if !self.is_current_version(review.version()) {
            return None;
        }
        let mut lines = Vec::with_capacity(review.scope_ranges().len());
        for range in review.scope_ranges() {
            let text = self.editor.paragraph(self.version, range.paragraph).ok()?.get(range.bytes.clone())?;
            lines.push(format!("[구역 {} · 문단 {} · {}자]\r\n{text}",
                range.paragraph.section + 1, range.paragraph.index + 1, text.chars().count()));
        }
        Some(lines.join("\r\n\r\n"))
    }
}
