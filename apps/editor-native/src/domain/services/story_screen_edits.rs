//! 바탕쪽, 머리말/꼬리말 and 쪽 번호 넣기 changes, each one history entry.

use super::*;
use crate::story_screens::{EditedStory, MasterPageChange};

impl<E: DocumentEngine> Editing<E> {
    pub(crate) fn change_master_pages(
        &self, document: &mut OpenDocument<E::Document, E::Checkpoint>, version: DocumentVersion, change: MasterPageChange,
    ) -> Result<(DocumentVersion, Option<EditedStory>), DocumentError> {
        if version != document.version() {
            return Err(DocumentError::StaleVersion);
        }
        self.record_change(document, |engine, document| engine.change_master_pages(document, change))
    }

    pub(crate) fn create_story_header_footer(
        &self, document: &mut OpenDocument<E::Document, E::Checkpoint>, version: DocumentVersion, section: usize, kind: HeaderFooterKind, pages: HeaderFooterPages, template: HeaderFooterTemplate,
    ) -> Result<(DocumentVersion, HeaderFooterAddress), DocumentError> {
        if version != document.version() {
            return Err(DocumentError::StaleVersion);
        }
        self.record_change(document, |engine, document| engine.create_story_header_footer(document, section, kind, pages, template))
    }

    pub(crate) fn insert_page_number(
        &self, document: &mut OpenDocument<E::Document, E::Checkpoint>, version: DocumentVersion, at: TextPosition, total: bool,
    ) -> Result<(DocumentVersion, TextPosition), DocumentError> {
        if version != document.version() {
            return Err(DocumentError::StaleVersion);
        }
        self.record_change(document, |engine, document| engine.insert_page_number(document, at, total))
    }
}
