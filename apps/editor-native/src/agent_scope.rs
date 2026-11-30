//! N031 — the body scope of an agent run.
//!
//! A window selection may cross paragraphs of one section. The run edits text ranges, one per
//! paragraph, so the span is cut at every paragraph break. The limits are those the run itself
//! enforces (`AgentLoop::with_ranges`): at most `MAX_SCOPES` ranges and `MAX_READ_CHARACTERS`
//! selected characters, so a selection the window accepts is one the run can start with.

use crate::{
    DocumentError, DocumentVersion, Jueony, Paragraph, TextPosition, TextRange,
    agent_context::MAX_SCOPES,
    document_context::{MAX_PARAGRAPHS, MAX_READ_CHARACTERS},
};

/// Why a body span cannot become the scope of an agent run.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SpanError {
    /// No character is selected, or the endpoints are out of order or not on character boundaries.
    InvalidSpan,
    /// The endpoints are in different sections.
    OtherSection,
    /// The span covers more paragraphs than one read listing shows.
    TooManyParagraphs,
    /// More than `MAX_SCOPES` paragraphs have selected characters.
    TooManyRanges,
    /// More than `MAX_READ_CHARACTERS` characters are selected.
    TooManyCharacters,
    /// A covered paragraph is not an editable body paragraph (a table anchor, a protected or
    /// structural paragraph).
    NotBody,
    Engine(DocumentError),
}

impl From<DocumentError> for SpanError {
    fn from(error: DocumentError) -> Self {
        Self::Engine(error)
    }
}

impl SpanError {
    /// A user-facing sentence for the notice bar.
    pub fn describe(self) -> &'static str {
        match self {
            Self::InvalidSpan | Self::Engine(_) => "본문에서 AI가 읽고 고칠 글자를 선택하세요.",
            Self::OtherSection => "한 구역 안의 본문만 한 번에 실행할 수 있습니다.",
            Self::TooManyParagraphs => "선택이 너무 많은 문단에 걸쳐 있습니다. 40개 문단 안에서 선택하세요.",
            Self::TooManyRanges => "글자가 선택된 문단은 한 번에 최대 8개입니다.",
            Self::TooManyCharacters => "한 번에 선택할 수 있는 본문은 최대 4,000자입니다.",
            Self::NotBody => "표나 보호된 문단이 섞인 선택은 실행할 수 없습니다.",
        }
    }
}

/// Cuts the body span `start..end` at paragraph breaks into the run's ranges, in document
/// order. Paragraphs with no selected character, such as an empty paragraph or a span that
/// starts at the end of a paragraph, contribute no range.
pub fn span_ranges(
    editor: &Jueony, version: DocumentVersion, start: TextPosition, end: TextPosition,
) -> Result<Vec<TextRange>, SpanError> {
    if start.paragraph.section != end.paragraph.section {
        return Err(SpanError::OtherSection);
    }
    if (end.paragraph.index, end.byte) <= (start.paragraph.index, start.byte) {
        return Err(SpanError::InvalidSpan);
    }
    let section = start.paragraph.section;
    if end.paragraph.index - start.paragraph.index >= MAX_PARAGRAPHS {
        return Err(SpanError::TooManyParagraphs);
    }
    let mut ranges = Vec::new();
    let mut characters = 0usize;
    for index in start.paragraph.index..=end.paragraph.index {
        let paragraph = Paragraph { section, index };
        let text = editor.paragraph(version, paragraph)?;
        let from = if index == start.paragraph.index { start.byte } else { 0 };
        let to = if index == end.paragraph.index { end.byte } else { text.len() };
        let selected = text.get(from..to).ok_or(SpanError::InvalidSpan)?;
        if selected.is_empty() {
            continue;
        }
        characters += selected.chars().count();
        if characters > MAX_READ_CHARACTERS {
            return Err(SpanError::TooManyCharacters);
        }
        let range = TextRange { paragraph, bytes: from..to };
        if !editor.is_editable_body_selection(version, range.clone()) {
            return Err(SpanError::NotBody);
        }
        ranges.push(range);
        if ranges.len() > MAX_SCOPES {
            return Err(SpanError::TooManyRanges);
        }
    }
    if ranges.is_empty() {
        return Err(SpanError::InvalidSpan);
    }
    Ok(ranges)
}
