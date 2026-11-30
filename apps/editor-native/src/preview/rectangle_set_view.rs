use super::{Preview, document_page};
use jueony_editor_native::view_preferences::{
    CellDocumentFingerprint, rectangle_set_view::StoredRectangleSet,
};
use jueony_editor_native::{BodyObjectAddress, TextPosition};

/// Ordered selection on a page that exposes four to thirty-two eligible direct rectangles.
/// The click order shares `rectangle_triple_focus`: a page exposes either its exact
/// triple or this set, so the stored indices always address the projection in use.
impl Preview {
    pub(crate) fn begin_rectangle_set_drag(
        &mut self, x: f64, y: f64, extend: bool,
    ) -> Option<super::TextDrag> {
        let page = self.page()?;
        let index = page.index;
        let hit = page.basic_rectangle_set.iter().rposition(|rectangle| rectangle.hits(x, y))?;
        let anchor = page.basic_rectangle_set[hit].owner.anchor;
        let mut selected = self.rectangle_triple_focus.as_ref()
            .filter(|(version, page, _)| extend && *version == self.version && *page == index)
            .map_or_else(Vec::new, |(_, _, selected)| selected.clone());
        if let Some(position) = selected.iter().position(|&selection| selection == hit) {
            selected.remove(position);
        } else {
            selected.push(hit);
        }
        let caret = TextPosition { paragraph: anchor, byte: 0 };
        self.set_pointer_selection(caret, caret)?;
        let count = selected.len();
        self.rectangle_triple_focus = (count != 0).then(|| (self.version, index, selected));
        self.show_notice(match count {
            0 => "사각형 선택을 해제했습니다.".to_owned(),
            1 => "사각형을 선택했습니다.".to_owned(),
            count => format!("사각형 {count}개를 선택했습니다."),
        });
        Some(super::TextDrag { version: self.version, anchor: super::PointerPosition::Picture })
    }

    /// Owners in click order; the last one is the active rectangle.
    pub(crate) fn rectangle_set_highlights(&self) -> Vec<BodyObjectAddress> {
        let Some((version, index, selected)) = &self.rectangle_triple_focus else { return Vec::new() };
        let Some(page) = self.page().filter(|page| page.index == *index && self.version == *version)
            else { return Vec::new() };
        selected.iter()
            .map(|&selection| page.basic_rectangle_set.get(selection).map(|rectangle| rectangle.owner))
            .collect::<Option<Vec<_>>>().unwrap_or_default()
    }

    pub(crate) fn capture_rectangle_set_view(
        &self, fingerprint: CellDocumentFingerprint,
    ) -> Option<StoredRectangleSet> {
        let page = self.page()?;
        let order = self.rectangle_set_highlights();
        let candidates: Vec<_> = page.basic_rectangle_set.iter().map(|rectangle| rectangle.owner).collect();
        StoredRectangleSet::capture(fingerprint, page.index, &candidates, &order)
    }

    /// Applies a saved click order only when every owner is still in the page's complete eligible set.
    pub(crate) fn restore_rectangle_set_view(
        &mut self, fingerprint: CellDocumentFingerprint, saved: &StoredRectangleSet,
    ) -> bool {
        let Ok(page) = document_page(&self.editor, self.version, saved.page()) else { return false };
        let candidates: Vec<_> = page.basic_rectangle_set.iter().map(|rectangle| rectangle.owner).collect();
        let Some(order) = saved.restore(fingerprint, page.index, &candidates) else { return false };
        let Some(&active) = order.last() else { return false };
        let caret = TextPosition { paragraph: candidates[active].anchor, byte: 0 };
        if self.set_pointer_selection(caret, caret).is_none() {
            return false;
        }
        self.rectangle_focus = None;
        self.rectangle_pair_focus = None;
        self.rectangle_triple_focus = Some((self.version, page.index, order));
        self.page = Some(page);
        true
    }
}
