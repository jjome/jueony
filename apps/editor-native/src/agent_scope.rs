//! N031 — the body scope of an agent run.
//!
//! A window selection may cross paragraphs of one section. The run edits text ranges, one per
//! paragraph, so the span is cut at every paragraph break. The limits are those the run itself
//! enforces (`AgentLoop::with_ranges`): at most `MAX_SCOPES` ranges and `MAX_READ_CHARACTERS`
//! selected characters, so a selection the window accepts is one the run can start with.
//!
//! A range may also hold characters of several stored character shapes ("runs"). The engine
//! replaces text by deleting it and inserting the new text at the same place, and inserted text
//! takes the shape of the character before it — except at a paragraph start, where it takes the
//! shape stored at position 0 after the deletion. So new text written where a run begins would
//! take the previous run's shape. `ShapeRuns::split` turns one approved replacement into engine
//! replacements that each insert inside the run they replace:
//!
//! 1. Only the changed middle is replaced: the common prefix and suffix of the old and new text
//!    stay untouched, with their shapes.
//! 2. Pure deletion is always allowed: every remaining character keeps its own shape.
//! 3. A change inside one run is one replacement. If it starts where the run begins (or at the
//!    range start after a different shape, or at the paragraph start), the run's first old
//!    character is deleted on its own and the new text is inserted after it, so it keeps the
//!    run's shape.
//! 4. A change across runs is cut at the run boundaries. This needs the new middle to have as
//!    many characters as the old one, so the n-th new character takes the n-th old character's
//!    run; each piece then follows rule 3.
//!
//! Refused, with nothing applied:
//!
//! * pure insertion exactly where a run begins inside the range, or at the range start when the
//!   character before the range has another shape — the new text has no shape of its own there;
//! * a change across runs whose new middle has a different character count;
//! * more than `MAX_SHAPE_RUNS` runs in one range.

use std::ops::Range;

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
    /// The text being edited is a table cell, text box or other story, not the body. The run's
    /// read and edit protocol addresses body paragraphs only.
    OtherStory,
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
            Self::OtherStory => "표 셀, 글상자, 머리말·꼬리말 안의 글자는 아직 AI 실행 범위로 쓸 수 없습니다. 본문 문단을 선택하세요.",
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

/// Most stored character shape runs one range may hold.
pub const MAX_SHAPE_RUNS: usize = 16;

/// Why a replacement cannot be written over the runs of a range without changing a shape.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SplitRefusal {
    /// Pure insertion where a run begins, or at the range start after a different shape.
    InsertAtBoundary,
    /// The change crosses runs and its new text has a different character count.
    CrossesRuns,
    /// The range holds more than `MAX_SHAPE_RUNS` runs.
    TooManyRuns,
    /// The range is not text of the paragraph at this revision.
    InvalidRange,
    Engine(DocumentError),
}

/// One engine replacement, in bytes relative to the range start.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ShapedPiece {
    pub bytes: Range<usize>,
    pub replacement: String,
}

/// The stored character shape runs of one captured range.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ShapeRuns {
    /// Byte offsets, relative to the range start, where a run of another shape begins. Ascending
    /// and strictly inside the range.
    boundaries: Vec<usize>,
    /// The character before the range has another shape than the range's first character.
    after_transition: bool,
    /// The range starts at the paragraph start.
    paragraph_start: bool,
}

impl ShapeRuns {
    /// Reads the runs of `range` from the engine's stored shapes, one character pair at a time.
    pub fn capture(editor: &Jueony, version: DocumentVersion, range: &TextRange) -> Result<Self, SplitRefusal> {
        let text = editor.paragraph(version, range.paragraph).map_err(SplitRefusal::Engine)?;
        let selected = text.get(range.bytes.clone()).ok_or(SplitRefusal::InvalidRange)?;
        let same = |bytes: Range<usize>| editor.body_range_has_single_character_shape(
            version, TextRange { paragraph: range.paragraph, bytes },
        );
        let mut boundaries = Vec::new();
        let mut previous = None;
        for (offset, character) in selected.char_indices() {
            let at = range.bytes.start + offset;
            if let Some(previous) = previous {
                if !same(previous..at + character.len_utf8()).map_err(SplitRefusal::Engine)? {
                    boundaries.push(offset);
                    if boundaries.len() >= MAX_SHAPE_RUNS {
                        return Err(SplitRefusal::TooManyRuns);
                    }
                }
            }
            previous = Some(at);
        }
        let first = selected.chars().next().map_or(0, char::len_utf8);
        // As A003: a pair whose sameness cannot be confirmed counts as a transition.
        let after_transition = first > 0 && text[..range.bytes.start].char_indices().next_back()
            .is_some_and(|(previous, _)| same(previous..range.bytes.start + first) != Ok(true));
        Ok(Self { boundaries, after_transition, paragraph_start: range.bytes.start == 0 })
    }

    /// Runs given directly, for callers that already know them.
    pub fn new(
        before: &str, boundaries: Vec<usize>, after_transition: bool, paragraph_start: bool,
    ) -> Result<Self, SplitRefusal> {
        if boundaries.len() >= MAX_SHAPE_RUNS {
            return Err(SplitRefusal::TooManyRuns);
        }
        let ordered = boundaries.windows(2).all(|pair| pair[0] < pair[1]);
        let inside = boundaries.iter().all(|&at| 0 < at && at < before.len() && before.is_char_boundary(at));
        if !ordered || !inside {
            return Err(SplitRefusal::InvalidRange);
        }
        Ok(Self { boundaries, after_transition, paragraph_start })
    }

    /// Whether the range holds more than one run.
    pub fn is_mixed(&self) -> bool {
        !self.boundaries.is_empty()
    }

    pub fn boundaries(&self) -> &[usize] {
        &self.boundaries
    }

    /// Whether new text written at `at` (relative) would not take the shape of the run there.
    fn starts_run(&self, at: usize) -> bool {
        if at == 0 { self.after_transition || self.paragraph_start } else { self.boundaries.contains(&at) }
    }

    /// The engine replacements that write `after` over the range's old text `before` while every
    /// new character takes the shape of the run it replaces. Empty when nothing changes.
    pub fn split(&self, before: &str, after: &str) -> Result<Vec<ShapedPiece>, SplitRefusal> {
        if before == after {
            return Ok(Vec::new());
        }
        if self.boundaries.last().is_some_and(|&last| last >= before.len()) {
            return Err(SplitRefusal::InvalidRange);
        }
        let prefix = before.chars().zip(after.chars()).take_while(|(old, new)| old == new)
            .map(|(old, _)| old.len_utf8()).sum::<usize>();
        let suffix = before[prefix..].chars().rev().zip(after[prefix..].chars().rev())
            .take_while(|(old, new)| old == new).map(|(old, _)| old.len_utf8()).sum::<usize>();
        let changed = prefix..before.len() - suffix;
        let inserted = &after[prefix..after.len() - suffix];
        if changed.is_empty() {
            // Pure insertion takes the shape of the character before it.
            if (changed.start == 0 && self.after_transition) || self.boundaries.contains(&changed.start) {
                return Err(SplitRefusal::InsertAtBoundary);
            }
            return Ok(vec![ShapedPiece { bytes: changed, replacement: inserted.to_owned() }]);
        }
        if inserted.is_empty() {
            return Ok(vec![ShapedPiece { bytes: changed, replacement: String::new() }]);
        }
        let mut cuts = vec![changed.start];
        cuts.extend(self.boundaries.iter().copied().filter(|&at| changed.start < at && at < changed.end));
        cuts.push(changed.end);
        let segments: Vec<Range<usize>> = cuts.windows(2).map(|pair| pair[0]..pair[1]).collect();
        let texts: Vec<&str> = if segments.len() == 1 {
            vec![inserted]
        } else {
            let counts: Vec<usize> = segments.iter().map(|segment| before[segment.clone()].chars().count()).collect();
            if inserted.chars().count() != counts.iter().sum::<usize>() {
                return Err(SplitRefusal::CrossesRuns);
            }
            let mut rest = inserted;
            counts.into_iter().map(|count| {
                let end = rest.char_indices().nth(count).map_or(rest.len(), |(at, _)| at);
                let (piece, tail) = rest.split_at(end);
                rest = tail;
                piece
            }).collect()
        };
        let mut pieces: Vec<ShapedPiece> = Vec::new();
        let mut push = |bytes: Range<usize>, text: &str| {
            if bytes.is_empty() && text.is_empty() {
                return;
            }
            // An insertion right before the next run's first-character deletion becomes one
            // replacement: the engine deletes, then inserts after the previous run's character.
            if let Some(last) = pieces.last_mut().filter(|last| last.bytes.is_empty() && last.bytes.start == bytes.start) {
                last.bytes = bytes;
                last.replacement.push_str(text);
                return;
            }
            pieces.push(ShapedPiece { bytes, replacement: text.to_owned() });
        };
        for (segment, text) in segments.into_iter().zip(texts) {
            if before[segment.clone()] == *text {
                continue;
            }
            if !self.starts_run(segment.start) {
                push(segment, text);
                continue;
            }
            let first = before[segment.clone()].chars().next().map_or(0, char::len_utf8);
            push(segment.start..segment.start + first, "");
            push(segment.start + first..segment.end, text);
        }
        Ok(pieces)
    }
}
