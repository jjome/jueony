//! A [`StoryEdit`] as one history entry: 찾아 바꾸기 with formats, 조판 부호 지우기, 필드 지우기,
//! 차례 and 참고 문헌 fields and page numbers, anywhere in the document.

use super::{Editing, EngineDocument};
use crate::adapters::RhwpWrap;
use crate::contracts::DocumentError;
use crate::model::{CellParagraph, DocumentVersion, TextPosition};
use crate::story_edits::{StoryAddress, StoryEdit, StoryEditOutcome, StoryFormat, StoryParagraphInfo};

impl Editing<RhwpWrap> {
    pub(crate) fn apply_story_edit(
        &self, document: &mut EngineDocument<RhwpWrap>, version: DocumentVersion, edit: &StoryEdit,
    ) -> Result<(DocumentVersion, StoryEditOutcome), DocumentError> {
        if document.version() != version {
            return Err(DocumentError::StaleVersion);
        }
        self.record_optional_change(document, |_, document| {
            RhwpWrap::apply_story_edit(document, edit).map(|outcome| {
                let changed = outcome.changed > 0;
                (outcome, changed)
            })
        })
    }

    pub(crate) fn story_paragraphs(&self, document: &EngineDocument<RhwpWrap>) -> Vec<StoryParagraphInfo> {
        RhwpWrap::story_paragraphs(&document.document)
    }

    pub(crate) fn story_format_matches(
        &self, document: &EngineDocument<RhwpWrap>, ranges: &[(StoryAddress, std::ops::Range<usize>)], format: &StoryFormat,
    ) -> Vec<bool> {
        RhwpWrap::story_format_matches(&document.document, ranges, format)
    }

    pub(crate) fn cell_story_address(&self, document: &EngineDocument<RhwpWrap>, at: CellParagraph) -> Option<StoryAddress> {
        RhwpWrap::cell_story_address(&document.document, at)
    }

    pub(crate) fn story_text_place(&self, document: &EngineDocument<RhwpWrap>, at: &StoryAddress) -> Option<crate::CommentParagraph> {
        RhwpWrap::story_text_place(&document.document, at)
    }

    pub(crate) fn story_caption_place(&self, document: &EngineDocument<RhwpWrap>, at: &StoryAddress) -> Option<crate::TextBoxPlace> {
        RhwpWrap::story_caption_place(&document.document, at)
    }

    pub(crate) fn body_line_starts(&self, document: &EngineDocument<RhwpWrap>) -> Vec<TextPosition> {
        RhwpWrap::body_line_starts(&document.document)
    }

    pub(crate) fn document_properties(&self, document: &EngineDocument<RhwpWrap>) -> Vec<(String, String)> {
        RhwpWrap::document_properties(&document.document)
    }

    pub(crate) fn story_styles(&self, document: &EngineDocument<RhwpWrap>) -> Vec<(u8, String, bool)> {
        RhwpWrap::story_styles(&document.document)
    }
}
