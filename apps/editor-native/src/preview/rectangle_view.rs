use super::{Preview, document_page};
use jueony_editor_native::view_preferences::{
    CellDocumentFingerprint, rectangle_view::{StoredRectangleSelection, StoredRectangleTriple},
};
use jueony_editor_native::TextPosition;

impl Preview {
    pub(crate) fn begin_rectangle_triple_drag(
        &mut self, x: f64, y: f64, extend: bool,
    ) -> Option<super::TextDrag> {
        let page = self.page()?;
        let index = page.index;
        let rectangles = page.basic_rectangle_triple?;
        let hit = rectangles.iter().rposition(|rectangle| rectangle.hits(x, y))?;
        let mut selected = self.rectangle_triple_focus.as_ref()
            .filter(|(version, page, _)| extend && *version == self.version && *page == index)
            .map_or_else(Vec::new, |(_, _, selected)| selected.clone());
        if let Some(position) = selected.iter().position(|&selection| selection == hit) {
            selected.remove(position);
        } else {
            selected.push(hit);
        }
        let caret = TextPosition { paragraph: rectangles[hit].owner.anchor, byte: 0 };
        self.set_pointer_selection(caret, caret)?;
        if !selected.is_empty() {
            self.rectangle_triple_focus = Some((self.version, index, selected));
        }
        Some(super::TextDrag { version: self.version, anchor: super::PointerPosition::Picture })
    }

    pub(crate) fn rectangle_triple_highlights(&self) -> [Option<jueony_editor_native::BodyObjectAddress>; 3] {
        let mut highlights = [None; 3];
        let Some((version, index, selected)) = &self.rectangle_triple_focus else { return highlights };
        let Some(rectangles) = self.page().filter(|page| page.index == *index && self.version == *version)
            .and_then(|page| page.basic_rectangle_triple) else { return highlights };
        for (slot, &selection) in highlights.iter_mut().zip(selected) {
            *slot = Some(rectangles[selection].owner);
        }
        highlights
    }

    pub(crate) fn clear_rectangle_triple_focus(&mut self) {
        self.rectangle_triple_focus = None;
    }

    pub(crate) fn has_rectangle_focus(&self) -> bool {
        self.rectangle_focus.is_some() || self.rectangle_pair_focus.is_some() || self.has_rectangle_triple_focus()
            || self.has_rectangle_object_mix() || self.has_group_child_order() || self.has_cell_text_box_focus()
            || self.has_deep_group_focus()
    }

    pub(crate) fn has_rectangle_triple_focus(&self) -> bool {
        self.rectangle_triple_focus.as_ref().is_some_and(|(version, index, _)| {
            self.version == *version && self.page().is_some_and(|page| page.index == *index)
        })
    }

    pub(crate) fn capture_rectangle_triple_view(
        &self, fingerprint: CellDocumentFingerprint,
    ) -> Option<StoredRectangleTriple> {
        let [Some(first), Some(second), Some(active)] = self.rectangle_triple_highlights() else { return None };
        StoredRectangleTriple::capture(fingerprint, self.page()?.index, [first, second, active])
    }

    pub(crate) fn restore_rectangle_triple_view(
        &mut self, fingerprint: CellDocumentFingerprint, saved: StoredRectangleTriple,
    ) {
        let Ok(page) = document_page(&self.editor, self.version, saved.page()) else { return };
        let Some(rectangles) = page.basic_rectangle_triple else { return };
        let Some(order) = saved.restore(fingerprint, page.index, rectangles.map(|rectangle| rectangle.owner))
            else { return };
        let caret = TextPosition { paragraph: rectangles[order[2]].owner.anchor, byte: 0 };
        if self.set_pointer_selection(caret, caret).is_some() {
            self.rectangle_triple_focus = Some((self.version, page.index, order.to_vec()));
            self.page = Some(page);
        }
    }

    pub(crate) fn capture_rectangle_view(
        &self, fingerprint: CellDocumentFingerprint,
    ) -> Option<StoredRectangleSelection> {
        let (rectangle, _) = self.selected_rectangle()?;
        StoredRectangleSelection::capture(
            fingerprint, &self.editor, self.version, self.page()?.index, rectangle.owner,
        ).ok()
    }

    pub(crate) fn restore_rectangle_view(
        &mut self, fingerprint: CellDocumentFingerprint, saved: StoredRectangleSelection,
    ) {
        let Ok(page) = document_page(&self.editor, self.version, saved.page()) else { return };
        let Some(rectangle) = page.basic_rectangle else { return };
        let Ok(current) = saved.restore(fingerprint, &self.editor, self.version) else { return };
        if self.editor.rectangle_selection(self.version, page.index, rectangle.owner).ok() != Some(current) {
            return;
        }
        let bounds = rectangle.bounds;
        let x = if rectangle.fill.is_some() { bounds.x + bounds.width / 2.0 } else { bounds.x };
        let y = bounds.y + bounds.height / 2.0;
        let caret = TextPosition { paragraph: rectangle.owner.anchor, byte: 0 };
        if rectangle.hits(x, y) && self.set_pointer_selection(caret, caret).is_some() {
            let index = page.index;
            self.page = Some(page);
            self.rectangle_focus = Some((self.version, index, rectangle, (x, y)));
        }
    }
}

impl Preview {
    pub(crate) fn begin_rectangle_pair_drag(
        &mut self, x: f64, y: f64, extend: bool,
    ) -> Option<super::TextDrag> {
        let page = self.page()?;
        let index = page.index;
        let pair = page.basic_rectangle_pair?;
        let hit = pair.iter().position(|rectangle| rectangle.hits(x, y))?;
        let previous = self.rectangle_pair_focus
            .filter(|&(version, page, _, _)| version == self.version && page == index);
        let earlier = previous.and_then(|(_, _, first, last)| {
            let active = last.unwrap_or(first);
            (extend && active != hit).then_some(active)
                .or_else(|| (extend && last == Some(hit)).then_some(first))
        });
        let caret = TextPosition { paragraph: pair[hit].owner.anchor, byte: 0 };
        self.set_pointer_selection(caret, caret)?;
        self.rectangle_pair_focus = Some((self.version, index, earlier.unwrap_or(hit), earlier.map(|_| hit)));
        Some(super::TextDrag { version: self.version, anchor: super::PointerPosition::Picture })
    }

    pub(crate) fn rectangle_pair_highlights(&self) -> [Option<jueony_editor_native::BodyObjectAddress>; 2] {
        let Some((version, index, first, last)) = self.rectangle_pair_focus else { return [None; 2] };
        let Some(page) = self.page().filter(|page| page.index == index && version == self.version) else {
            return [None; 2];
        };
        let Some(pair) = page.basic_rectangle_pair else { return [None; 2] };
        [Some(pair[first].owner), last.map(|index| pair[index].owner)]
    }

    pub(crate) fn capture_rectangle_pair_view(
        &self, fingerprint: CellDocumentFingerprint,
    ) -> Option<jueony_editor_native::view_preferences::rectangle_view::StoredRectanglePair> {
        let [Some(first), Some(last)] = self.rectangle_pair_highlights() else { return None };
        jueony_editor_native::view_preferences::rectangle_view::StoredRectanglePair::capture(
            fingerprint, self.page()?.index, [first, last],
        )
    }

    pub(crate) fn restore_rectangle_pair_view(
        &mut self, fingerprint: CellDocumentFingerprint,
        saved: jueony_editor_native::view_preferences::rectangle_view::StoredRectanglePair,
    ) {
        let Ok(page) = document_page(&self.editor, self.version, saved.page()) else { return };
        let Some(pair) = page.basic_rectangle_pair else { return };
        let Some([first, last]) = saved.restore(fingerprint, page.index, pair.map(|rectangle| rectangle.owner))
            else { return };
        let caret = TextPosition { paragraph: pair[last].owner.anchor, byte: 0 };
        if self.set_pointer_selection(caret, caret).is_some() {
            self.rectangle_pair_focus = Some((self.version, page.index, first, Some(last)));
            self.page = Some(page);
        }
    }
}
