//! Public reads and edits over every paragraph of a document, wherever it stands.

use super::Jueony;
use crate::contracts::DocumentError;
use crate::model::{CellParagraph, DocumentVersion, TextPosition};
use crate::story_edits::{StoryAddress, StoryEdit, StoryEditOutcome, StoryFormat, StoryParagraphInfo};

impl Jueony {
    /// Makes `edit` as one undoable change. The version stays when nothing changed.
    pub fn apply_story_edit(&mut self, version: DocumentVersion, edit: &StoryEdit) -> Result<(DocumentVersion, StoryEditOutcome), DocumentError> {
        self.host.apply_story_edit(version, edit)
    }

    /// Every paragraph of the document with its 조판 부호, in document order.
    pub fn story_paragraphs(&self, version: DocumentVersion) -> Result<Vec<StoryParagraphInfo>, DocumentError> {
        self.host.story_paragraphs(version)
    }

    /// Whether each range and its paragraph have `format`.
    pub fn story_format_matches(
        &self, version: DocumentVersion, ranges: &[(StoryAddress, std::ops::Range<usize>)], format: &StoryFormat,
    ) -> Result<Vec<bool>, DocumentError> {
        self.host.story_format_matches(version, ranges, format)
    }

    /// A body table cell's paragraph as a story address.
    pub fn cell_story_address(&self, version: DocumentVersion, at: CellParagraph) -> Result<Option<StoryAddress>, DocumentError> {
        self.host.cell_story_address(version, at)
    }

    /// The caret's own address of a paragraph in the body, a cell or a body text box.
    pub fn story_text_place(&self, version: DocumentVersion, at: &StoryAddress) -> Result<Option<crate::CommentParagraph>, DocumentError> {
        self.host.story_text_place(version, at)
    }

    /// The caption a paragraph stands in, to open on its editing screen; None for one that has none
    /// (the object is in a group, a 머리말/꼬리말 or a 바탕쪽).
    pub fn story_caption_place(&self, version: DocumentVersion, at: &StoryAddress) -> Result<Option<crate::TextBoxPlace>, DocumentError> {
        self.host.story_caption_place(version, at)
    }

    /// Where each line of the body starts.
    pub fn body_line_starts(&self, version: DocumentVersion) -> Result<Vec<TextPosition>, DocumentError> {
        self.host.body_line_starts(version)
    }

    /// 문서 속성's names and values, the document's own ones included; times are UTC.
    pub fn document_properties(&self, version: DocumentVersion) -> Result<Vec<(String, String)>, DocumentError> {
        self.host.document_properties(version)
    }

    /// The styles: (number, name, whether it is a character style).
    pub fn story_styles(&self, version: DocumentVersion) -> Result<Vec<(u8, String, bool)>, DocumentError> {
        self.host.story_styles(version)
    }
}
