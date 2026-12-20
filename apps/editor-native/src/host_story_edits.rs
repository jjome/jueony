//! Story edits and reads for the open document.

use super::Host;
use crate::contracts::DocumentError;
use crate::model::{CellParagraph, DocumentVersion, TextPosition};
use crate::story_edits::{StoryAddress, StoryEdit, StoryEditOutcome, StoryFormat, StoryParagraphInfo};

impl Host {
    pub(crate) fn apply_story_edit(&mut self, version: DocumentVersion, edit: &StoryEdit) -> Result<(DocumentVersion, StoryEditOutcome), DocumentError> {
        let document = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.apply_story_edit(document, version, edit)
    }

    pub(crate) fn story_paragraphs(&self, version: DocumentVersion) -> Result<Vec<StoryParagraphInfo>, DocumentError> {
        Ok(self.editing.story_paragraphs(self.current_document(version)?))
    }

    pub(crate) fn story_format_matches(
        &self, version: DocumentVersion, ranges: &[(StoryAddress, std::ops::Range<usize>)], format: &StoryFormat,
    ) -> Result<Vec<bool>, DocumentError> {
        Ok(self.editing.story_format_matches(self.current_document(version)?, ranges, format))
    }

    pub(crate) fn cell_story_address(&self, version: DocumentVersion, at: CellParagraph) -> Result<Option<StoryAddress>, DocumentError> {
        Ok(self.editing.cell_story_address(self.current_document(version)?, at))
    }

    pub(crate) fn story_text_place(&self, version: DocumentVersion, at: &StoryAddress) -> Result<Option<crate::CommentParagraph>, DocumentError> {
        Ok(self.editing.story_text_place(self.current_document(version)?, at))
    }

    pub(crate) fn story_caption_place(&self, version: DocumentVersion, at: &StoryAddress) -> Result<Option<crate::TextBoxPlace>, DocumentError> {
        Ok(self.editing.story_caption_place(self.current_document(version)?, at))
    }

    pub(crate) fn body_line_starts(&self, version: DocumentVersion) -> Result<Vec<TextPosition>, DocumentError> {
        Ok(self.editing.body_line_starts(self.current_document(version)?))
    }

    pub(crate) fn document_properties(&self, version: DocumentVersion) -> Result<Vec<(String, String)>, DocumentError> {
        Ok(self.editing.document_properties(self.current_document(version)?))
    }

    pub(crate) fn story_styles(&self, version: DocumentVersion) -> Result<Vec<(u8, String, bool)>, DocumentError> {
        Ok(self.editing.story_styles(self.current_document(version)?))
    }
}
