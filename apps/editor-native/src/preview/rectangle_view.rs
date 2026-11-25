use super::{Preview, document_page};
use jueony_editor_native::view_preferences::{
    CellDocumentFingerprint, rectangle_view::StoredRectangleSelection,
};
use jueony_editor_native::TextPosition;

impl Preview {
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
