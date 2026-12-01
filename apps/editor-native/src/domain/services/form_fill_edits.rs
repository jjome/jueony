//! N040 Agent: the `{{항목}}` replacements of one reviewed form fill, committed under one
//! checkpoint. The body, table cells, a merged cell and header/footer paragraphs change as one
//! revision and one Undo step; any failed replacement restores the checkpoint.
use super::*;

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

impl<E: DocumentEngine> Editing<E> {
    /// Applies every replacement of `edits` at `version` as one revision with one history entry.
    pub(crate) fn fill_form_markers(
        &self, document: &mut EngineDocument<E>, version: DocumentVersion, edits: &FormFillEdits,
    ) -> Result<DocumentVersion, DocumentError> {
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
        let (next, _) = self.record_projected_change(document, version, |engine, document| {
            // Right to left keeps the remaining byte offsets anchored to the reviewed revision.
            for (range, replacement) in body.iter().rev() {
                engine.replace(document, range.clone(), replacement)?;
            }
            if let Some((cell, original, replacement)) = &edits.merged {
                engine.replace_merged_primary_paragraph(document, *cell, original, replacement)?;
            }
            for (range, replacement) in &edits.cells {
                engine.replace_cell_text(document, range.clone(), replacement)?;
            }
            for story in &edits.stories {
                engine.replace_header_footer_form_text(
                    document, story.page, story.address, story.paragraph, story.bytes.clone(), &story.replacement,
                )?;
            }
            Ok(true)
        }, |_| Ok(()))?;
        Ok(next)
    }
}
