//! N040 Agent: the `{{항목}}` replacements of one reviewed form fill, committed under one
//! checkpoint. The body, table cells, a merged cell and header/footer paragraphs change as one
//! revision and one Undo step. The filled form is read back before anything is recorded: a
//! failed replacement or a refused read-back restores the checkpoint, so there is no new
//! revision, no history entry, and the Undo and Redo stacks stay as they were.
use super::*;
// The form projections and their types are approval reads; the body edge is a plain read.
use crate::contracts::{DocumentApprovals, DocumentReads};

/// Every replacement of one reviewed form fill.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct FormFillEdits {
    /// Body markers, as reviewed. They apply right to left within each paragraph.
    pub(crate) body: Vec<(TextRange, String)>,
    /// The merged cell's primary paragraph: its reviewed text and the filled text.
    pub(crate) merged: Option<(CellParagraph, String, String)>,
    /// Cell markers, later markers of a paragraph first.
    pub(crate) cells: Vec<(CellTextRange, String)>,
    /// Header/footer markers on the page where each is shown, later markers first.
    pub(crate) stories: Vec<FormStoryEdit>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct FormStoryEdit {
    pub(crate) page: u32,
    pub(crate) address: HeaderFooterAddress,
    pub(crate) paragraph: usize,
    pub(crate) bytes: Range<usize>,
    pub(crate) replacement: String,
}

impl FormFillEdits {
    pub(crate) fn is_empty(&self) -> bool {
        self.body.is_empty() && self.merged.is_none() && self.cells.is_empty() && self.stories.is_empty()
    }
}

/// Which projection the filled form is read back through.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum FormReadKind {
    /// Every paragraph of the single body section.
    Plain,
    /// The direct flat table form.
    Table,
    /// The direct header/footer story form.
    Stories,
}

/// The filled form as the engine reads it before the fill is recorded.
pub(crate) enum FormReadBack<T, S> {
    Plain(Vec<String>),
    Table(T),
    Stories(S),
}

/// The read-back did not show the reviewed form. The checkpoint was restored.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct FormReadBackRefused;

impl<E: DocumentReads + DocumentApprovals> Editing<E> {
    /// Applies every replacement of `edits` at `version`, reads the form back through `read` and
    /// records one revision with one history entry only when `accept` approves the read-back.
    pub(crate) fn fill_form_markers(
        &self, document: &mut EngineDocument<E>, version: DocumentVersion, edits: &FormFillEdits,
        read: FormReadKind, accept: impl FnOnce(FormReadBack<E::TableForm, E::StoryForm>) -> bool,
    ) -> Result<Result<DocumentVersion, FormReadBackRefused>, DocumentError> {
        if document.version() != version {
            return Err(DocumentError::StaleVersion);
        }
        if edits.is_empty() {
            return Err(DocumentError::InvalidRange);
        }
        let mut body: Vec<&(TextRange, String)> = edits.body.iter().collect();
        body.sort_by_key(|(range, _)| (range.paragraph.section, range.paragraph.index, range.bytes.start));
        if body.windows(2).any(|pair| {
            let (left, right) = (&pair[0].0, &pair[1].0);
            left.paragraph == right.paragraph && left.bytes.end > right.bytes.start
        }) {
            return Err(DocumentError::InvalidRange);
        }
        let next = version.next().ok_or(DocumentError::RevisionExhausted)?;
        #[cfg(windows)]
        let _policy = document.hold_edit_policy()?;
        let previous = self.engine.checkpoint(&mut document.document)?;
        let filled = self.apply_form_edits(&mut document.document, &body, edits)
            .and_then(|()| self.read_form(&document.document, read));
        let readback = match filled {
            Ok(readback) => readback,
            Err(error) => {
                self.engine.restore(&mut document.document, &previous)?;
                return Err(error);
            }
        };
        if !accept(readback) {
            self.engine.restore(&mut document.document, &previous)?;
            return Ok(Err(FormReadBackRefused));
        }
        self.engine.record_tracked_edit(&mut document.document, &previous)?;
        document.history.record_edit(previous);
        document.version = next;
        Ok(Ok(next))
    }

    fn apply_form_edits(
        &self, document: &mut E::Document, body: &[&(TextRange, String)], edits: &FormFillEdits,
    ) -> Result<(), DocumentError> {
        // Right to left keeps the remaining byte offsets anchored to the reviewed revision.
        for (range, replacement) in body.iter().rev() {
            self.engine.replace(document, range.clone(), replacement)?;
        }
        if let Some((cell, original, replacement)) = &edits.merged {
            self.engine.replace_merged_primary_paragraph(document, *cell, original, replacement)?;
        }
        for (range, replacement) in &edits.cells {
            self.engine.replace_cell_text(document, range.clone(), replacement)?;
        }
        for story in &edits.stories {
            self.engine.replace_header_footer_form_text(
                document, story.page, story.address, story.paragraph, story.bytes.clone(), &story.replacement,
            )?;
        }
        Ok(())
    }

    fn read_form(
        &self, document: &E::Document, read: FormReadKind,
    ) -> Result<FormReadBack<E::TableForm, E::StoryForm>, DocumentError> {
        Ok(match read {
            FormReadKind::Plain => {
                let end = self.engine.single_section_body_edge(document, true).ok_or(DocumentError::InvalidRange)?;
                let rows = (0..=end.paragraph.index)
                    .map(|index| self.engine.paragraph(document, Paragraph { index, ..end.paragraph }).map(str::to_owned))
                    .collect::<Result<Vec<_>, _>>()?;
                FormReadBack::Plain(rows)
            }
            FormReadKind::Table => FormReadBack::Table(self.engine.flat_table_form(document)?),
            FormReadKind::Stories => FormReadBack::Stories(self.engine.direct_story_form(document)?),
        })
    }
}
