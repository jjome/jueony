//! N031 (5차) — the read side of an agent run over one story: a table cell, a header or a footer.
//!
//! The run engine addresses text by `Paragraph` and `TextRange`. A story run keeps those types in
//! *story coordinates*: `Paragraph { section: 0, index: i }` is the i-th paragraph of the story,
//! and every turn's payload names the story (`AgentContextBuilder::set_story`) so the addresses
//! never pass for body paragraphs.
//!
//! The host reads the story's paragraphs at the approved revision and hands them over with the
//! user's approval. Every lookup first checks that the editor and revision are still the live
//! ones, so the snapshot is the live text whenever it is read. The read budget, overlap counting,
//! the "read before edit" rule and the edit scope are the body context's
//! (`document_context::ApprovedDocumentContext`).

use std::{collections::BTreeMap, ops::Range, sync::Arc};

use crate::{
    DocumentVersion, Jueony, Paragraph, TextRange,
    agent_context::StoryLabel,
    agent_ports::{DocumentReadFacade, ReadWindow},
    document_context::{ContextError, MAX_PARAGRAPHS, MAX_READ_CHARACTERS, ParagraphList, length, merge_window},
};

/// A local lookup capability over one approved story at one approved revision.
pub struct ApprovedStoryContext {
    editor: Arc<()>,
    version: DocumentVersion,
    story: StoryLabel,
    paragraphs: Vec<String>,
    editable: Vec<TextRange>,
    read: BTreeMap<usize, Vec<Range<usize>>>,
    characters_read: usize,
}

impl ApprovedStoryContext {
    /// `paragraphs` is the story's text at `version`, as the host read it from the story the user
    /// approved; `editable` are the approved ranges in story coordinates.
    pub fn from_user_approval(
        editor: &Jueony, version: DocumentVersion, story: StoryLabel, paragraphs: Vec<String>,
        editable: Vec<TextRange>,
    ) -> Result<Self, ContextError> {
        let _locations = editor.source_locations(version)?;
        if paragraphs.is_empty() || paragraphs.len() > MAX_PARAGRAPHS {
            return Err(ContextError::InvalidRange);
        }
        for range in &editable {
            let inside = range.paragraph.section == 0 && paragraphs.get(range.paragraph.index)
                .is_some_and(|text| text.get(range.bytes.clone()).is_some());
            if !inside {
                return Err(ContextError::InvalidRange);
            }
        }
        Ok(Self {
            editor: editor.review_identity(), version, story, paragraphs, editable,
            read: BTreeMap::new(), characters_read: 0,
        })
    }

    /// The revision this approval covers.
    pub fn version(&self) -> DocumentVersion {
        self.version
    }

    pub fn story(&self) -> &StoryLabel {
        &self.story
    }

    /// The approved text of one story paragraph.
    pub fn paragraph(&self, paragraph: Paragraph) -> Result<&str, ContextError> {
        if paragraph.section != 0 {
            return Err(ContextError::InvalidRange);
        }
        self.paragraphs.get(paragraph.index).map(String::as_str).ok_or(ContextError::InvalidRange)
    }

    pub fn characters_read(&self) -> usize {
        self.characters_read
    }

    fn check_current(&self, editor: &Jueony) -> Result<(), ContextError> {
        if !Arc::ptr_eq(&self.editor, &editor.review_identity()) {
            return Err(ContextError::WrongEditor);
        }
        let _locations = editor.source_locations(self.version)?;
        Ok(())
    }

    /// The story's paragraph addresses. Listing spends no text budget and authorizes no edit.
    fn list(&self, section: usize, offset: usize) -> Result<ParagraphList, ContextError> {
        if section != 0 {
            return Err(ContextError::InvalidRange);
        }
        let mut paragraphs: Vec<_> = (0..self.paragraphs.len()).skip(offset).take(MAX_PARAGRAPHS + 1)
            .map(|index| Paragraph { section: 0, index }).collect();
        let next_offset = if paragraphs.len() > MAX_PARAGRAPHS {
            paragraphs.pop();
            Some(offset.checked_add(MAX_PARAGRAPHS).ok_or(ContextError::InvalidRange)?)
        } else {
            None
        };
        Ok(ParagraphList { paragraphs, next_offset })
    }

    /// Offsets are Unicode scalar indices. Overlapping reads spend only new characters.
    fn read(&mut self, paragraph: Paragraph, start: usize, count: usize) -> Result<ReadWindow, ContextError> {
        if !(1..=MAX_READ_CHARACTERS).contains(&count) {
            return Err(ContextError::InvalidRange);
        }
        let text = self.paragraph(paragraph)?;
        let mut boundaries = text.char_indices().map(|(byte, _)| byte).chain([text.len()]);
        let first = boundaries.nth(start).ok_or(ContextError::InvalidRange)?;
        let mut end = start;
        let mut last = first;
        for byte in boundaries.by_ref().take(count) {
            end += 1;
            last = byte;
        }
        let next_offset = boundaries.next().map(|_| end);
        let window = text[first..last].to_owned();
        let key = paragraph.index;
        if !self.read.contains_key(&key) && self.read.len() >= MAX_PARAGRAPHS {
            return Err(ContextError::BudgetExceeded);
        }
        let previous = self.read.get(&key).map_or(&[][..], Vec::as_slice);
        let updated = merge_window(previous, start..end);
        let newly_read = length(&updated) - length(previous);
        if newly_read > MAX_READ_CHARACTERS - self.characters_read {
            return Err(ContextError::BudgetExceeded);
        }
        self.read.insert(key, updated);
        self.characters_read += newly_read;
        Ok(ReadWindow { text: window, characters: start..end, next_offset })
    }

    /// Verifies read coverage for an approved edit, in story coordinates.
    fn check_edit(&self, range: &TextRange) -> Result<(), ContextError> {
        let text = self.paragraph(range.paragraph)?;
        let selected = text.get(range.bytes.clone()).ok_or(ContextError::InvalidRange)?;
        if !self.editable.iter().any(|allowed| allowed.paragraph == range.paragraph
            && allowed.bytes.start <= range.bytes.start && range.bytes.end <= allowed.bytes.end)
        {
            return Err(ContextError::OutsideEditScope);
        }
        let start = text[..range.bytes.start].chars().count();
        let end = start + selected.chars().count();
        let written = if selected.is_empty() {
            start.saturating_sub(1)..end + usize::from(range.bytes.end < text.len())
        } else {
            start..end
        };
        let covered = self.read.get(&range.paragraph.index).is_some_and(|windows| {
            windows.iter().any(|window| window.start <= written.start && written.end <= window.end)
        });
        if !covered {
            return Err(ContextError::UnreadRange);
        }
        Ok(())
    }
}

/// The read facade of a story run over the live editor and one story approval.
pub struct StoryReadFacade<'a> {
    editor: &'a Jueony,
    context: &'a mut ApprovedStoryContext,
}

impl<'a> StoryReadFacade<'a> {
    pub fn new(editor: &'a Jueony, context: &'a mut ApprovedStoryContext) -> Self {
        Self { editor, context }
    }
}

impl DocumentReadFacade for StoryReadFacade<'_> {
    fn check_current(&self) -> Result<(), ContextError> {
        self.context.check_current(self.editor)
    }

    fn list(&self, section: usize, offset: usize) -> Result<ParagraphList, ContextError> {
        self.context.check_current(self.editor)?;
        self.context.list(section, offset)
    }

    fn read(&mut self, paragraph: Paragraph, start: usize, count: usize) -> Result<ReadWindow, ContextError> {
        self.context.check_current(self.editor)?;
        self.context.read(paragraph, start, count)
    }

    fn check_edit(&self, range: &TextRange) -> Result<(), ContextError> {
        self.context.check_current(self.editor)?;
        self.context.check_edit(range)
    }

    fn characters_read(&self) -> usize {
        self.context.characters_read()
    }
}
