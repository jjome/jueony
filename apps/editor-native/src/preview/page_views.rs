//! What 쪽 배열, 편집 화면 나누기 and the task panes read from the document: pages other than the
//! shown one, and a place (page, caret and block) to come back to.

use super::*;
use jueony_editor_native::{PageBinding, StoryPosition};

/// Where a pane of 편집 화면 나누기 was left: its page, caret and block.
#[derive(Clone, Debug)]
pub(crate) struct PagePlace {
    pub(crate) page: u32,
    pub(crate) version: DocumentVersion,
    caret: Option<StoryPosition>,
    anchor: Option<StoryPosition>,
}

impl Preview {
    /// Page `index` (0-based) as it is laid out now.
    pub(crate) fn page_copy(&self, index: u32) -> Option<DocumentPage> {
        document_page(&self.editor, self.version, index).ok()
    }

    /// Lets `read` see the document as if `page` were the shown one.
    pub(crate) fn with_page<T>(&mut self, page: DocumentPage, read: impl FnOnce(&Self) -> T) -> (DocumentPage, T) {
        let shown = self.page.replace(page);
        let value = read(self);
        let page = std::mem::replace(&mut self.page, shown);
        // `read` only borrows, so the page put in is still there.
        (page.expect("the page shown for reading"), value)
    }

    /// Shows page `index` without moving the caret; false when it is shown already or cannot be.
    pub(crate) fn turn_to_page(&mut self, index: u32) -> bool {
        if self.page().is_some_and(|page| page.index == index) {
            return false;
        }
        let Some(page) = self.page_copy(index) else { return false };
        self.clear_wrapped_line_end();
        self.clear_rectangle_focus();
        self.clear_picture_pair_focus();
        self.page = Some(page);
        self.cancel_read_only_body_span();
        true
    }

    pub(crate) fn page_place(&self) -> PagePlace {
        let anchor = self.selection.anchor().filter(|anchor| self.cell_focus.is_none() && *anchor != self.caret)
            .map(|anchor| StoryPosition { paragraph: DocumentSourceLocation::Body(anchor.paragraph), byte: anchor.byte });
        PagePlace {
            page: self.page().map_or(0, |page| page.index), version: self.version,
            caret: self.caret_history_mark().map(|(_, caret, _)| caret), anchor,
        }
    }

    /// Goes back to `place`, moved along with what was edited since; a place of another document
    /// leaves everything as it is.
    pub(crate) fn restore_page_place(&mut self, place: &PagePlace) {
        if place.version.document != self.version.document {
            return;
        }
        let changes = self.text_changes_since(place.version);
        let moved = |position: StoryPosition| changes.iter().fold(position, |position, change| change.map(position));
        if let Some(caret) = place.caret.map(moved) {
            let _ = self.move_caret_to_story(caret);
            if let (Some(StoryPosition { paragraph: DocumentSourceLocation::Body(from), byte: start }),
                DocumentSourceLocation::Body(to)) = (place.anchor.map(moved), caret.paragraph)
            {
                let _ = self.set_body_selection(
                    TextPosition { paragraph: to, byte: caret.byte }, TextPosition { paragraph: from, byte: start }, true,
                );
            }
        }
        let last = self.page_count().unwrap_or(1).saturating_sub(1);
        self.turn_to_page(place.page.min(last));
    }

    /// The paper and 제본 of the section page `index` belongs to.
    pub(crate) fn page_setup_at(&self, index: u32) -> Option<(SectionPageSetup, Option<PageBinding>)> {
        let section = self.page_start_position(index).map_or_else(|_| self.active_section(), |at| at.paragraph.section);
        let setup = self.editor.section_page_setup(self.version, section).ok()?;
        Some((setup, self.editor.section_page_binding(self.version, section).ok()))
    }
}
