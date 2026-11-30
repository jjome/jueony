//! Read-only projections of a business form for field filling.
//!
//! The wrapper inventories a direct flat table form or a form made of direct
//! header and footer stories. These projections keep its structure evidence
//! opaque and hand the caller each paragraph in Jueony addresses.

use super::*;

/// One located paragraph of an inventoried form.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct FormSourceRow {
    pub(crate) target: FormSourceTarget,
    pub(crate) text: String,
    /// One stored character-shape ID per character of `text`.
    pub(crate) character_shapes: Vec<u32>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum FormSourceTarget {
    /// A body or table-cell paragraph of a direct flat table form.
    Source { location: DocumentSourceLocation, column_span: u16, two_paragraph_cell: bool },
    /// A body paragraph beside direct stories. A read-only one only anchors its stories.
    Body { paragraph: Paragraph, editable: bool },
    /// A paragraph of a direct header or footer and the page it is shown on, if any.
    Story { address: HeaderFooterAddress, paragraph: usize, page: Option<u32> },
}

/// A direct flat table form, its stories and the evidence of its grid and structure.
pub(crate) struct TableFormProjection(pub(super) rhwp_wrap::FlatTableForm);

impl TableFormProjection {
    /// Table paragraphs in source order, then the direct story paragraphs.
    pub(crate) fn rows(&self) -> Vec<FormSourceRow> {
        self.0.paragraphs.iter().map(|paragraph| FormSourceRow {
            target: FormSourceTarget::Source {
                location: app_source_location(paragraph.location),
                column_span: paragraph.column_span,
                two_paragraph_cell: paragraph.two_paragraph_cell,
            },
            text: paragraph.text.clone(),
            character_shapes: paragraph.character_shapes.clone(),
        }).chain(story_rows(&self.0.story_paragraphs)).collect()
    }

    /// The same table, physical page, cell rectangles and story owners.
    pub(crate) fn same_grid(&self, other: &Self) -> bool {
        self.0.same_grid(&other.0)
    }

    /// The same grid and every non-text section record and resource.
    pub(crate) fn preserves_structure(&self, other: &Self) -> bool {
        self.0.preserves_structure(&other.0)
    }
}

/// A form made of direct header and footer stories and the evidence of their owners.
pub(crate) struct StoryFormProjection(pub(super) rhwp_wrap::DirectStoryForm);

impl StoryFormProjection {
    pub(crate) fn rows(&self) -> Vec<FormSourceRow> {
        story_rows(&self.0.paragraphs).collect()
    }

    /// The same page count and the same story owners on each page.
    pub(crate) fn same_story_owners(&self, other: &Self) -> bool {
        self.0.same_story_owners(&other.0)
    }

    /// The same story owners and every non-text section record and resource.
    pub(crate) fn preserves_structure(&self, other: &Self) -> bool {
        self.0.preserves_structure(&other.0)
    }
}

fn story_rows(paragraphs: &[rhwp_wrap::DirectStoryFormParagraph]) -> impl Iterator<Item = FormSourceRow> + '_ {
    paragraphs.iter().map(|row| FormSourceRow {
        target: match row.target {
            rhwp_wrap::DirectStoryFormTarget::Body { address, editable } =>
                FormSourceTarget::Body { paragraph: app_paragraph(address), editable },
            rhwp_wrap::DirectStoryFormTarget::Story { address, paragraph, page } =>
                FormSourceTarget::Story { address: footer_address(address), paragraph, page },
        },
        text: row.text.clone(),
        character_shapes: row.character_shapes.clone(),
    })
}
