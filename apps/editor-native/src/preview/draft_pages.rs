//! G091: an unsaved draft whose text box sits past the first page reopens on that page.
use super::{Preview, document_page};
use jueony_editor_native::{DocumentPage, DocumentVersion, Paragraph, TextPosition};

/// The most pages a recovered draft searches for its text box.
pub(super) const MAX_DRAFT_PAGES: u32 = 64;

impl Preview {
    /// Indexes of the pages a recovered draft of `version` may search, first page first.
    pub(super) fn draft_page_indexes(&self, version: DocumentVersion) -> std::ops::Range<u32> {
        let total = self.editor.page_layout(version, 0..1).map_or(0, |layout| layout.total_pages);
        0..total.min(MAX_DRAFT_PAGES)
    }

    /// Page `index` of `version`, reusing the displayed page when it is that page.
    pub(super) fn draft_page(&self, version: DocumentVersion, index: u32) -> Option<DocumentPage> {
        match self.page() {
            Some(page) if page.index == index && self.version == version => Some(page.clone()),
            _ => document_page(&self.editor, version, index).ok(),
        }
    }

    /// Shows `page`. Past the first page the body caret moves to the start of the object's
    /// anchor paragraph, or the next one, when that position is painted on `page`.
    pub(super) fn show_draft_page(&mut self, version: DocumentVersion, page: DocumentPage, anchor: Paragraph) -> bool {
        if self.version != version {
            return false;
        }
        if page.index != 0 {
            let following = anchor.index.checked_add(1).map(|index| Paragraph { index, ..anchor });
            let caret = [Some(anchor), following].into_iter().flatten()
                .map(|paragraph| TextPosition { paragraph, byte: 0 })
                .find(|&at| self.editor.caret_rect(version, at).is_ok_and(|rect| rect.page_index == page.index));
            let Some(caret) = caret else { return false };
            if self.set_pointer_selection(caret, caret).is_none() {
                return false;
            }
        }
        self.page = Some(page);
        true
    }
}
