//! 바탕쪽 and 머리말/꼬리말 edited on the page, and 쪽 번호 넣기.

use super::*;
use crate::story_screens::{DocumentStories, EditedStory, MasterPageChange, MasterPageInfo, StoryScreen, TextBoxPlace};

impl Jueony {
    /// Every 바탕쪽 and 머리말/꼬리말 of the document, in order.
    pub fn document_stories(&self, version: DocumentVersion) -> Result<DocumentStories, DocumentError> {
        self.host.document_stories(version)
    }

    /// The 바탕쪽 drawn on page `page`: its section's own, or the one of a section before it that
    /// it goes on with.
    pub fn page_master(&self, version: DocumentVersion, page: u32) -> Result<Option<MasterPageInfo>, DocumentError> {
        self.host.page_master(version, page)
    }

    /// The 머리말 or 꼬리말 drawn on page `page`, whatever it holds.
    pub fn shown_header_footer(&self, version: DocumentVersion, page: u32, kind: HeaderFooterKind) -> Result<Option<HeaderFooterAddress>, DocumentError> {
        self.host.shown_header_footer(version, page, kind)
    }

    /// The editing screen of `story` with page `page` behind it, or else the first page it is
    /// drawn on. What is edited there goes back with [`Self::set_hidden_comment_story_in`].
    pub fn story_screen(&self, version: DocumentVersion, story: EditedStory, page: u32) -> Result<StoryScreen, DocumentError> {
        self.host.story_screen(version, story, page)
    }

    /// The text box drawn at a point of page `page`, in a group and in a turned one too; of linked
    /// boxes the first, which holds their text.
    pub fn text_box_at(&self, version: DocumentVersion, page: u32, x: f64, y: f64) -> Result<Option<TextBoxPlace>, DocumentError> {
        self.host.text_box_at(version, page, x, y)
    }

    /// The place of the text box that is the object at `path`, or of the first one in that group.
    pub fn text_box_of(&self, version: DocumentVersion, path: &crate::ObjectPath) -> Result<Option<TextBoxPlace>, DocumentError> {
        self.host.text_box_of(version, path)
    }

    /// The editing screen of the 각주 or 미주 at `place`, with the page it is drawn on behind it
    /// (`page` when it is there). With `typed`, what its open screen holds now, only that page and
    /// the note's place there. What is edited goes back with [`Self::set_hidden_comment_story_in`].
    pub fn note_screen(
        &self, version: DocumentVersion, place: &crate::annotations::ControlPlace, page: u32, typed: Option<&[u8]>,
    ) -> Result<StoryScreen, DocumentError> {
        self.host.note_screen(version, place, page, typed)
    }

    /// Moves the body of an editing screen's own document to `area` ([`StoryScreen::area`]); not
    /// an edit.
    pub fn set_story_area(&mut self, version: DocumentVersion, area: [u32; 4]) -> Result<(), DocumentError> {
        self.host.set_story_area(version, area)
    }

    /// Which step of the document's history it stands at, and the step 다시 실행 would do. Steps
    /// keep their numbers through undo and redo, and no two in any document share one.
    pub fn history_place(&self, version: DocumentVersion) -> Result<(u64, Option<u64>), DocumentError> {
        self.host.history_place(version)
    }

    /// One change of the document's 바탕쪽 as one undo step; gives the one it made or changed.
    pub fn change_master_pages(&mut self, version: DocumentVersion, change: MasterPageChange) -> Result<(DocumentVersion, Option<EditedStory>), DocumentError> {
        self.host.change_master_pages(version, change)
    }

    /// A new 머리말/꼬리말 in `section` in one of the 마당 layouts, whatever else the section holds, as one undo step.
    pub fn create_story_header_footer(
        &mut self, version: DocumentVersion, section: usize, kind: HeaderFooterKind, pages: HeaderFooterPages, template: HeaderFooterTemplate,
    ) -> Result<(DocumentVersion, HeaderFooterAddress), DocumentError> {
        self.host.create_story_header_footer(version, section, kind, pages, template)
    }

    /// 쪽 번호 넣기 (or 전체 쪽수) at the body caret, as one undo step; gives the caret after it.
    pub fn insert_page_number(&mut self, version: DocumentVersion, at: TextPosition, total: bool) -> Result<(DocumentVersion, TextPosition), DocumentError> {
        self.host.insert_page_number(version, at, total)
    }
}
