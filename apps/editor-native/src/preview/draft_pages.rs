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
    /// anchor paragraph, the next one or a body run painted on `page` when one of them has caret
    /// geometry there. Otherwise the page is shown with the body caret left where it was: the
    /// restored object selection does not depend on it, and an HWP paragraph that begins with an
    /// anchored text box can have no caret geometry at all.
    pub(super) fn show_draft_page(&mut self, version: DocumentVersion, page: DocumentPage, anchor: Paragraph) -> bool {
        if self.version != version {
            return false;
        }
        if page.index != 0 {
            let on_page = |at: TextPosition| self.editor.caret_rect(version, at).is_ok_and(|rect| rect.page_index == page.index);
            let following = anchor.index.checked_add(1).map(|index| Paragraph { index, ..anchor });
            // The start of a paragraph that holds an anchored object may have no caret geometry,
            // as in the last paragraph of a document; any body run painted on the page will do.
            let caret = [Some(anchor), following].into_iter().flatten()
                .map(|paragraph| TextPosition { paragraph, byte: 0 })
                .find(|&at| on_page(at))
                .or_else(|| page.text.iter().find_map(|run| {
                    let (x, y) = (run.bounds.x + run.bounds.width / 2.0, run.bounds.y + run.bounds.height / 2.0);
                    self.editor.hit_test_body(version, page.index, x, y).ok().flatten().filter(|&at| on_page(at))
                }));
            if let Some(caret) = caret {
                // A failed caret move leaves the previous body caret; the page is still shown.
                let _ = self.set_pointer_selection(caret, caret);
            }
        }
        self.page = Some(page);
        true
    }
}
