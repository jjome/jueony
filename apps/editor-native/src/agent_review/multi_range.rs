//! N031 — one body review over a selection that crosses paragraphs.
//!
//! The review is the regular `WindowAgentReview`: the same tool port and round, the same
//! structure units per range in the approval window, the same same-format copy check and the
//! same single batch commit (`replace_text_batch_for_preview`), so the change is one Undo step.
//! Only the scope differs: one slot per paragraph of the span instead of slots inside one
//! selected paragraph.

use std::sync::Arc;

use jueony_editor_native::{DocumentVersion, Jueony, TextPosition, TextRange, agent_context::MAX_SCOPES};

use super::{AgentEditError, AgentToolPort, AgentToolPortError, WindowAgentReview, document_error};

impl WindowAgentReview {
    /// Captures the per-paragraph `ranges` of one body span: two to `MAX_SCOPES` ranges, one per
    /// paragraph, in document order within one section. Paragraphs anchoring a table are refused
    /// like the single-paragraph capture refuses them.
    pub(crate) fn capture_ranges(
        editor: &Jueony, version: DocumentVersion, ranges: Vec<TextRange>,
    ) -> Result<Self, AgentToolPortError> {
        let refuse = |error| AgentToolPortError::Edit(error);
        if !(2..=MAX_SCOPES).contains(&ranges.len()) {
            return Err(refuse(AgentEditError::InvalidBatch));
        }
        if ranges.windows(2).any(|pair| pair[0].paragraph.section != pair[1].paragraph.section
            || pair[0].paragraph.index >= pair[1].paragraph.index)
        {
            return Err(refuse(AgentEditError::InvalidRange));
        }
        let mut texts = Vec::with_capacity(ranges.len());
        for range in &ranges {
            if range.bytes.is_empty() {
                return Err(refuse(AgentEditError::InvalidRange));
            }
            if !editor.tables(version, range.paragraph).map_err(document_error).map_err(refuse)?.is_empty() {
                return Err(refuse(AgentEditError::ProtectedRange));
            }
            let paragraph = editor.paragraph(version, range.paragraph).map_err(document_error).map_err(refuse)?;
            texts.push(paragraph.get(range.bytes.clone()).ok_or(refuse(AgentEditError::InvalidRange))?.to_owned());
        }
        // Each slot is captured and checked by the port exactly like a single selection's slots.
        let mut port = AgentToolPort::default();
        let round = port.begin(editor, version, &ranges)?;
        let last = &ranges[ranges.len() - 1];
        let caret = TextPosition { paragraph: last.paragraph, byte: last.bytes.end };
        Ok(Self {
            citation: None, read_range_guard: None, rewrite_scope: None, port, round,
            editor: editor.review_identity(), version, selection: ranges[0].clone(),
            text: texts.join("\n"), slots: ranges, caret, span: true,
        })
    }

    /// The agent run's review for its approved ranges: the regular single-selection review for one
    /// range, the span review for several.
    pub(crate) fn capture_scope(
        editor: &Jueony, version: DocumentVersion, ranges: &[TextRange],
    ) -> Result<Self, AgentToolPortError> {
        match ranges {
            [range] => Self::capture(editor, version, range.clone(), None),
            _ => Self::capture_ranges(editor, version, ranges.to_vec()),
        }
    }

    /// Whether this review stands for a selection across paragraphs.
    pub(crate) fn spans_paragraphs(&self) -> bool {
        self.span
    }

    /// The ranges this review may edit, by slot.
    pub(crate) fn scope_ranges(&self) -> &[TextRange] {
        &self.slots
    }

    /// The span counterpart of `matches_selection`: the same editor and the same ranges.
    pub(crate) fn matches_ranges(&self, editor: &Jueony, ranges: &[TextRange]) -> bool {
        self.span && Arc::ptr_eq(&self.editor, &editor.review_identity()) && self.slots == ranges
    }
}
