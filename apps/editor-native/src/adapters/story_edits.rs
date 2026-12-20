//! Every paragraph of a document and the changes 찾아 바꾸기, 조판 부호 지우기, 필드 지우기, 차례 and
//! 참고 문헌 make to them. The engine's own descriptions pass through as they are.

use super::{annotation_calls, app_paragraph, edit_error, engine_cell, story_screen_calls, Document, RhwpWrap};
use crate::contracts::DocumentError;
use crate::model::{CellParagraph, TextPosition};

pub use rhwp_wrap::{
    StoryAddress, StoryCharacterFormat, StoryControl, StoryEdit, StoryEditOutcome, StoryField, StoryFormat, StoryKind, StoryLine,
    StoryLineTabs, StoryParagraphFormat, StoryParagraphInfo, STORY_CONTROL_LABELS,
};

impl RhwpWrap {
    pub(crate) fn story_paragraphs(document: &Document) -> Vec<StoryParagraphInfo> {
        document.story_paragraphs()
    }

    pub(crate) fn story_format_matches(document: &Document, ranges: &[(StoryAddress, std::ops::Range<usize>)], format: &StoryFormat) -> Vec<bool> {
        document.story_format_matches(ranges, format)
    }

    pub(crate) fn cell_story_address(document: &Document, at: CellParagraph) -> Option<StoryAddress> {
        document.cell_story_address(engine_cell(at))
    }

    pub(crate) fn story_text_place(document: &Document, at: &StoryAddress) -> Option<crate::CommentParagraph> {
        document.story_text_place(at).map(annotation_calls::app_comment_paragraph)
    }

    pub(crate) fn story_caption_place(document: &Document, at: &StoryAddress) -> Option<crate::TextBoxPlace> {
        document.story_caption_place(at).and_then(story_screen_calls::app_box)
    }

    pub(crate) fn body_line_starts(document: &Document) -> Vec<TextPosition> {
        document.body_line_starts().into_iter().map(|(paragraph, byte)| TextPosition { paragraph: app_paragraph(paragraph), byte }).collect()
    }

    pub(crate) fn document_properties(document: &Document) -> Vec<(String, String)> {
        document.document_properties()
    }

    pub(crate) fn story_styles(document: &Document) -> Vec<(u8, String, bool)> {
        document.story_styles()
    }

    pub(crate) fn apply_story_edit(document: &mut Document, edit: &StoryEdit) -> Result<StoryEditOutcome, DocumentError> {
        document.apply_story_edit(edit).map_err(edit_error)
    }
}
