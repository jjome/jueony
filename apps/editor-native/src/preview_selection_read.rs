use jueony_editor_native::{
    DocumentSourceLocation, DocumentVersion, TextPosition, TextRange,
    selection_read::{ApprovedSelectionRead, SelectionReadReview},
};

use crate::preview::Preview;

impl Preview {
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
