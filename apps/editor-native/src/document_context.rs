use std::{collections::BTreeMap, ops::Range, sync::Arc};

use crate::{DocumentError, DocumentVersion, Jueony, Paragraph, TextRange};

pub const MAX_READ_CHARACTERS: usize = 4_000;
pub const MAX_PARAGRAPHS: usize = 40;

#[derive(Debug, PartialEq, Eq)]
pub enum ContextError {
    Document(DocumentError),
    WrongEditor,
    InvalidRange,
    BudgetExceeded,
    OutsideEditScope,
    UnreadRange,
}

impl From<DocumentError> for ContextError {
    fn from(error: DocumentError) -> Self {
        Self::Document(error)
    }
}

#[derive(Debug, PartialEq, Eq)]
pub struct ParagraphList {
    pub paragraphs: Vec<Paragraph>,
    pub next_offset: Option<usize>,
}

#[derive(Debug, PartialEq, Eq)]
pub struct ParagraphWindow<'a> {
    pub text: &'a str,
    pub characters: Range<usize>,
    pub next_offset: Option<usize>,
}

/// A local lookup capability for a document revision the caller explicitly approved.
/// The caller supplies the previously approved body edit scope, which may be empty.
pub struct ApprovedDocumentContext {
    editor: Arc<()>,
    version: DocumentVersion,
    editable: Vec<TextRange>,
    read: BTreeMap<(usize, usize), Vec<Range<usize>>>,
    characters_read: usize,
}

impl ApprovedDocumentContext {
    pub fn from_user_approval(
        editor: &Jueony, version: DocumentVersion, editable: Vec<TextRange>,
    ) -> Result<Self, ContextError> {
        let _locations = editor.source_locations(version)?;
        for range in &editable {
            editor.paragraph(version, range.paragraph)?
                .get(range.bytes.clone()).ok_or(ContextError::InvalidRange)?;
        }
        Ok(Self {
            editor: editor.review_identity(), version, editable,
            read: BTreeMap::new(), characters_read: 0,
        })
    }

    /// Returns addresses only. Listing never authorizes an edit or spends the text budget.
    pub fn list(
        &self, editor: &Jueony, section: usize, offset: usize,
    ) -> Result<ParagraphList, ContextError> {
        self.check_editor(editor)?;
        let mut paragraphs = editor.editable_body_addresses_in_section(self.version, section)?
            .skip(offset).take(MAX_PARAGRAPHS + 1).collect::<Vec<_>>();
        let next_offset = if paragraphs.len() > MAX_PARAGRAPHS {
            paragraphs.pop();
            Some(offset.checked_add(MAX_PARAGRAPHS).ok_or(ContextError::InvalidRange)?)
        } else {
            None
        };
        Ok(ParagraphList { paragraphs, next_offset })
    }

    /// Offsets are Unicode scalar indices. Overlapping reads spend only new characters.
    pub fn read<'a>(
        &mut self, editor: &'a Jueony, paragraph: Paragraph, start: usize, count: usize,
    ) -> Result<ParagraphWindow<'a>, ContextError> {
        self.check_editor(editor)?;
        if !(1..=MAX_READ_CHARACTERS).contains(&count) {
            return Err(ContextError::InvalidRange);
        }
        let text = editor.paragraph(self.version, paragraph)?;
        let mut boundaries = text.char_indices().map(|(byte, _)| byte).chain([text.len()]);
        let first = boundaries.nth(start).ok_or(ContextError::InvalidRange)?;
        let mut end = start;
        let mut last = first;
        for byte in boundaries.by_ref().take(count) {
            end += 1;
            last = byte;
        }
        let next_offset = boundaries.next().map(|_| end);
        let key = (paragraph.section, paragraph.index);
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
        Ok(ParagraphWindow { text: &text[first..last], characters: start..end, next_offset })
    }

    /// Verifies read coverage for an approved edit in native UTF-8 coordinates.
    /// Engine editability and final application approval remain separate.
    pub fn check_edit(&self, editor: &Jueony, range: &TextRange) -> Result<(), ContextError> {
        self.check_editor(editor)?;
        let text = editor.paragraph(self.version, range.paragraph)?;
        let selected = text.get(range.bytes.clone()).ok_or(ContextError::InvalidRange)?;
        if !self.editable.iter().any(|allowed| allowed.paragraph == range.paragraph
            && allowed.bytes.start <= range.bytes.start && range.bytes.end <= allowed.bytes.end)
        {
            return Err(ContextError::OutsideEditScope);
        }
        let start = text[..range.bytes.start].chars().count();
        let end = start + selected.chars().count();
        let written = if selected.is_empty() {
            // Insertion requires both adjacent scalars wherever they exist.
            start.saturating_sub(1)..end + usize::from(range.bytes.end < text.len())
        } else {
            start..end
        };
        let read = self.read.get(&(range.paragraph.section, range.paragraph.index));
        if !read.is_some_and(|windows| windows.iter().any(|window| {
            window.start <= written.start && written.end <= window.end
        })) {
            return Err(ContextError::UnreadRange);
        }
        Ok(())
    }

    /// The revision this approval covers. Any later revision needs a new approval.
    pub fn version(&self) -> DocumentVersion {
        self.version
    }

    /// Unicode scalars spent from the read budget so far. Overlapping reads count once.
    pub fn characters_read(&self) -> usize {
        self.characters_read
    }

    pub(crate) fn check_current(&self, editor: &Jueony) -> Result<(), ContextError> {
        self.check_editor(editor)?;
        let _locations = editor.source_locations(self.version)?;
        Ok(())
    }

    fn check_editor(&self, editor: &Jueony) -> Result<(), ContextError> {
        if !Arc::ptr_eq(&self.editor, &editor.review_identity()) {
            return Err(ContextError::WrongEditor);
        }
        Ok(())
    }
}

pub(crate) fn length(windows: &[Range<usize>]) -> usize {
    windows.iter().map(|window| window.len()).sum()
}

pub(crate) fn merge_window(previous: &[Range<usize>], window: Range<usize>) -> Vec<Range<usize>> {
    let mut sorted = previous.to_vec();
    sorted.push(window);
    sorted.sort_unstable_by_key(|range| range.start);
    let mut complete: Vec<Range<usize>> = Vec::new();
    for range in sorted {
        match complete.last_mut() {
            Some(last) if range.start <= last.end => last.end = last.end.max(range.end),
            _ => complete.push(range),
        }
    }
    complete
}
