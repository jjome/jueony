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
