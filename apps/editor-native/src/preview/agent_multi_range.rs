//! N031 — the live body selection as the scope of an agent run.
//!
//! `selected_bytes` keeps describing a selection inside the caret's paragraph for every other
//! command. The agent run reads the whole body span instead and cuts it at paragraph breaks
//! (`agent_scope::span_ranges`), with the same limits the run enforces.

use super::Preview;
use crate::agent_review::WindowAgentReview;
use jueony_editor_native::{
    TextRange,
    agent_scope::{SpanError, span_ranges},
};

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
