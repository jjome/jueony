//! 바탕쪽 and 머리말/꼬리말 editing screens: host routing.

use super::*;
use crate::story_screens::{DocumentStories, EditedStory, MasterPageChange, MasterPageInfo, StoryScreen, TextBoxPlace};

impl Host {
    pub(crate) fn document_stories(&self, version: DocumentVersion) -> Result<DocumentStories, DocumentError> {
        Ok(self.engine().document_stories(self.current_document(version)?.engine_document()))
    }

    pub(crate) fn page_master(&self, version: DocumentVersion, page: u32) -> Result<Option<MasterPageInfo>, DocumentError> {
        Ok(self.engine().page_master(self.current_document(version)?.engine_document(), page))
    }

    pub(crate) fn shown_header_footer(&self, version: DocumentVersion, page: u32, kind: HeaderFooterKind) -> Result<Option<HeaderFooterAddress>, DocumentError> {
        Ok(self.engine().shown_header_footer(self.current_document(version)?.engine_document(), page, kind))
    }

    pub(crate) fn story_screen(&self, version: DocumentVersion, story: EditedStory, page: u32) -> Result<StoryScreen, DocumentError> {
        self.engine().story_screen(self.current_document(version)?.engine_document(), story, page)
    }

    pub(crate) fn text_box_at(&self, version: DocumentVersion, page: u32, x: f64, y: f64) -> Result<Option<TextBoxPlace>, DocumentError> {
        Ok(self.engine().text_box_at(self.current_document(version)?.engine_document(), page, x, y))
    }

    pub(crate) fn text_box_of(&self, version: DocumentVersion, path: &crate::ObjectPath) -> Result<Option<TextBoxPlace>, DocumentError> {
        Ok(self.engine().text_box_of(self.current_document(version)?.engine_document(), path))
    }

    pub(crate) fn note_screen(
        &self, version: DocumentVersion, place: &crate::annotations::ControlPlace, page: u32, typed: Option<&[u8]>,
    ) -> Result<StoryScreen, DocumentError> {
        self.engine().note_screen(self.current_document(version)?.engine_document(), place, page, typed)
    }

    pub(crate) fn set_story_area(&mut self, version: DocumentVersion, area: [u32; 4]) -> Result<(), DocumentError> {
        let document = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.set_story_area(document, version, area)
    }

    /// Which step of the document's history it stands at, and the step 다시 실행 would do: steps
    /// keep their numbers through undo and redo, and no two in any document share one.
    pub(crate) fn history_place(&self, version: DocumentVersion) -> Result<(u64, Option<u64>), DocumentError> {
        Ok(self.current_document(version)?.history_place())
    }

    pub(crate) fn change_master_pages(&mut self, version: DocumentVersion, change: MasterPageChange) -> Result<(DocumentVersion, Option<EditedStory>), DocumentError> {
        let document = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.change_master_pages(document, version, change)
    }

    pub(crate) fn create_story_header_footer(
        &mut self, version: DocumentVersion, section: usize, kind: HeaderFooterKind, pages: HeaderFooterPages, template: HeaderFooterTemplate,
    ) -> Result<(DocumentVersion, HeaderFooterAddress), DocumentError> {
        let document = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.create_story_header_footer(document, version, section, kind, pages, template)
    }

    pub(crate) fn insert_page_number(&mut self, version: DocumentVersion, at: TextPosition, total: bool) -> Result<(DocumentVersion, TextPosition), DocumentError> {
        let document = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.insert_page_number(document, version, at, total)
    }
}
