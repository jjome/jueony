use jueony_editor_native::{
    CellTextPosition, DocumentSourceLocation, DocumentVersion, TextPosition, TextRange,
    selection_read::{ApprovedSelectionRead, SelectionReadReview},
};

use super::{CellFocus, Preview};
use std::sync::Arc;

pub(crate) struct LocalCellReadTarget {
    editor: Arc<()>,
    version: DocumentVersion,
    page: u32,
    focus: CellFocus,
}

impl Preview {
    pub(crate) fn capture_local_cell_read(&self) -> Option<(LocalCellReadTarget, &str)> {
        let focus = self.cell_focus?;
        let (page, range) = self.simple_cell_text_selection().ok()?;
        let paragraph = range.paragraph;
        if ![range.bytes.start, range.bytes.end].into_iter().all(|byte| {
            // The direct-cell geometry rejects controls, protection, merges and foreign owners.
            self.editor.cell_caret_rect(self.version, CellTextPosition { paragraph, byte })
                .is_ok_and(|caret| caret.page_index == page)
        }) {
            return None;
        }
        let text = self.editor.cell_paragraph(self.version, paragraph).ok()?.get(range.bytes)?;
        if text.chars().count() > jueony_editor_native::document_context::MAX_READ_CHARACTERS
            || text.chars().any(|ch| ch.is_control() || matches!(ch, '\u{fffc}' | '\u{2028}' | '\u{2029}'))
        {
            return None;
        }
        Some((LocalCellReadTarget { editor: self.editor.review_identity(), version: self.version, page, focus }, text))
    }

    pub(crate) fn local_cell_read_is_current(&self, target: &LocalCellReadTarget) -> bool {
        self.version == target.version && self.cell_focus == Some(target.focus)
            && self.page().is_some_and(|page| page.index == target.page)
            && Arc::ptr_eq(&self.editor.review_identity(), &target.editor)
    }

    pub(crate) fn local_read_selection(&self) -> Option<(DocumentVersion, TextRange)> {
        if self.has_body_span() {
            return None;
        }
        let snapshot = self.text_snapshot().ok()?;
        let DocumentSourceLocation::Body(paragraph) = snapshot.paragraph else { return None };
        let anchor = snapshot.anchor?;
        let bytes = anchor.min(snapshot.caret)..anchor.max(snapshot.caret);
        (!bytes.is_empty()).then_some((snapshot.version, TextRange { paragraph, bytes }))
    }

    pub(crate) fn layout_body_selection(&self) -> Option<TextRange> {
        let (version, range) = self.local_read_selection()?;
        let page = self.page()?.index;
        if !self.editor.source_locations(version).ok()?.any(|loc| loc == DocumentSourceLocation::Body(range.paragraph)) {
            return None;
        }
        [range.bytes.start, range.bytes.end].into_iter().all(|byte| {
            self.editor.caret_rect(version, TextPosition { paragraph: range.paragraph, byte })
                .is_ok_and(|caret| caret.page_index == page)
        }).then_some(range)
    }

    pub(crate) fn review_local_selection_read(&self) -> Option<(SelectionReadReview, String)> {
        let (version, range) = self.local_read_selection()?;
        let review = SelectionReadReview::capture(&self.editor, version, range.clone()).ok()?;
        let text = review.disclosure(&self.editor).ok()?;
        let body = self.text_snapshot().ok()?.text;
        let start = body.get(..range.bytes.start)?.chars().count();
        let end = start + text.chars().count();
        let description = format!(
            "구역 {} · 문단 {}\nUnicode 범위 {}..{} · 최대 1회 읽기\n로컬 읽기 전용\n\n선택한 원문\n{}",
            range.paragraph.section + 1, range.paragraph.index + 1, start, end, text,
        );
        Some((review, description))
    }

    pub(crate) fn finish_local_selection_read(&self, approval: ApprovedSelectionRead) -> Option<String> {
        let (version, range) = self.local_read_selection()?;
        approval.read(&self.editor, version, &range).ok()
    }
}
