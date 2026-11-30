//! Consumer contracts that extend `DocumentEngine` for the host's reads, style queries and
//! approval evidence.
//!
//! The host used to pass its engine document handle to associated functions of the rhwp-wrap
//! adapter. These traits are the same calls as engine methods, so the host depends on a
//! contract and the adapter alone names wrapper types. They live apart from the main trait
//! so that each group can grow without touching the long `DocumentEngine` declaration.

use super::{DocumentEngine, DocumentError};
use crate::model::{BodyCaretRect, PageLayout, TableAddress, TextPosition};
use crate::note_editing::BodyNoteAddress;
use crate::HeaderFooterAddress;

/// Read-only body, story and layout queries on an open engine document.
pub(crate) trait DocumentReads: DocumentEngine {
    /// Plain text of an ordered body span. The cut form also requires that one edit can join it.
    fn body_span_text(
        &self, document: &Self::Document, start: TextPosition, end: TextPosition, cut: bool,
    ) -> Result<String, DocumentError>;

    /// Read-only text and highlight fragments for ordered endpoints in different sections.
    fn read_body_section_projection(
        &self, document: &Self::Document, page: u32, start: TextPosition, end: TextPosition,
    ) -> Result<(String, Vec<crate::CellSearchFragment>), DocumentError>;

    /// The first or last selectable position of a single-section body.
    fn single_section_body_edge(&self, document: &Self::Document, end: bool) -> Option<TextPosition>;

    /// The document boundary when its outer paragraph is selectable body text.
    fn body_document_edge(&self, document: &Self::Document, end: bool) -> Option<TextPosition>;

    /// The page shown after moving the caret and its body caret on that page.
    fn page_after_caret(
        &self, document: &Self::Document, at: TextPosition, displayed: u32,
    ) -> Result<(Option<BodyCaretRect>, PageLayout), DocumentError>;

    /// Whether a disjoint-column HWP table ends in the empty tail the A036 edit expects.
    fn a036_hwp_empty_tail(&self, document: &Self::Document, table: TableAddress) -> bool;

    /// Whether a disjoint-column HWP table ends in the empty tail the A038 edit expects.
    fn a038_hwp_empty_tail(&self, document: &Self::Document, table: TableAddress) -> bool;

    fn two_paragraph_footnote_view(
        &self, document: &Self::Document, page: u32, address: BodyNoteAddress,
    ) -> Result<Option<String>, DocumentError>;

    fn three_paragraph_footnote_view(
        &self, document: &Self::Document, page: u32, address: BodyNoteAddress,
    ) -> Result<String, DocumentError>;

    fn extended_root_footnote_view(
        &self, document: &Self::Document, page: u32, address: BodyNoteAddress,
    ) -> Result<String, DocumentError>;

    fn four_paragraph_footnote_view(
        &self, document: &Self::Document, page: u32, address: BodyNoteAddress,
    ) -> Result<String, DocumentError>;

    /// The text and paragraph style fingerprints of a two-paragraph header or footer on a page.
    fn two_paragraph_header_footer(
        &self, document: &Self::Document, page: u32, address: HeaderFooterAddress,
    ) -> Option<(String, [[u8; 32]; 2])>;

    /// The text and paragraph style fingerprints of a header or footer form on a page.
    fn header_footer_form(
        &self, document: &Self::Document, page: u32, address: HeaderFooterAddress,
    ) -> Option<(String, Vec<[u8; 32]>)>;

    /// The single direct table and its stored SUM fields, read for a version comparison.
    fn comparison_source_sum_table<'a>(
        &self, document: &'a Self::Document, max_cells: usize,
    ) -> Option<crate::model::ComparisonSumTable<'a>>;

    /// UTF-8 byte range of the laid-out body line that holds the position on this page.
    #[cfg(windows)]
    fn body_line_range(&self, document: &Self::Document, page: u32, at: TextPosition) -> Option<std::ops::Range<usize>>;

    /// The visible source line and its wrapped trailing caret, when the layout verifies it.
    #[cfg(windows)]
    fn visible_body_line_end(
        &self, document: &Self::Document, page: u32, at: TextPosition,
    ) -> Option<(std::ops::Range<usize>, Option<BodyCaretRect>)>;

    /// The first or last complete body line inside a page-local viewport of x, y, width and height.
    #[cfg(windows)]
    fn viewport_body_line(
        &self, document: &Self::Document, page: u32, viewport: [f64; 4], end: bool,
    ) -> Option<(TextPosition, usize, Option<BodyCaretRect>)>;

    #[cfg(windows)]
    fn group_text_hit(&self, document: &Self::Document, page: u32, x: f64, y: f64) -> Option<crate::GroupTextHit>;

    #[cfg(windows)]
    fn nested_group_text_hit(
        &self, document: &Self::Document, page: u32, x: f64, y: f64,
    ) -> Option<crate::NestedGroupTextHit>;

    #[cfg(windows)]
    fn direct_group_text_hit(
        &self, document: &Self::Document, page: u32, x: f64, y: f64,
    ) -> Option<crate::DirectGroupTextHit>;

    #[cfg(windows)]
    fn nested_group_text_view(
        &self, document: &Self::Document, page: u32, x: f64, y: f64,
    ) -> Option<(crate::NestedGroupTextHit, String)>;

    #[cfg(windows)]
    fn direct_group_text_view(
        &self, document: &Self::Document, page: u32, x: f64, y: f64,
    ) -> Option<(crate::DirectGroupTextHit, String)>;

    /// Whether repeated table titles from the origin page stay where a reviewed edit left them.
    #[cfg(windows)]
    fn verify_table_title_layout(&self, document: &Self::Document, table: TableAddress, page: u32) -> Result<(), DocumentError>;

    /// What identifies a root footnote as a story.
    #[cfg(windows)]
    fn root_footnote_story_evidence(
        &self, document: &Self::Document, address: BodyNoteAddress,
    ) -> Option<crate::story_evidence::StoryEvidence>;

    /// What identifies a declared header or footer as a story.
    #[cfg(windows)]
    fn header_footer_story_evidence(
        &self, document: &Self::Document, address: HeaderFooterAddress,
    ) -> Option<crate::story_evidence::StoryEvidence>;
}

/// Stored style, formula and character style queries on an open engine document.
pub(crate) trait DocumentStyleReads: DocumentEngine {
    /// Engine evidence for one stored SUM or direct formula refresh that a user approves.
    type SumRefreshPlan;

    fn preview_stored_sum_refresh(
        &self, document: &Self::Document, source: crate::CellParagraph, include_average: bool,
    ) -> Result<Self::SumRefreshPlan, DocumentError>;

    fn preview_stored_formula_edit(
        &self, document: &Self::Document, source: crate::CellParagraph, expression: &str, format: &str,
    ) -> Result<Self::SumRefreshPlan, DocumentError>;

    /// The stored expression, precision and cached value of a cell formula.
    fn stored_formula_parts<'a>(
        &self, document: &'a Self::Document, source: crate::CellParagraph,
    ) -> Option<(&'a str, &'a str, &'a str)>;

    fn stored_table_formula<'a>(&self, document: &'a Self::Document, source: crate::CellParagraph) -> Option<&'a str>;

    /// Whether a named character style owns its shape and which text stores it.
    fn character_style_link(&self, document: &Self::Document, style: u8) -> Result<crate::CharacterStyleLink, DocumentError>;

    #[cfg(windows)]
    fn paragraph_style_owners(&self, document: &Self::Document, style: u8) -> Result<crate::ParagraphStyleOwners, DocumentError>;

    /// Paragraph and character shape IDs a paragraph style declares.
    #[cfg(windows)]
    fn paragraph_style_shape_ids(&self, document: &Self::Document, style: u8) -> Result<(u16, u16), DocumentError>;

    /// Style, paragraph shape and character shape of the primary paragraph of a merged cell.
    #[cfg(windows)]
    fn merged_primary_paragraph_shape_ids(
        &self, document: &Self::Document, target: crate::CellParagraph,
    ) -> Result<(u8, u16, u32), DocumentError>;

    /// The payload fingerprint and stored size of a direct inline PNG.
    #[cfg(windows)]
    fn inline_png_view_stamp(
        &self, document: &Self::Document, owner: crate::BodyObjectAddress,
    ) -> Option<(crate::view_preferences::DocumentContentFingerprint, crate::PageLength, crate::PageLength)>;

    #[cfg(windows)]
    fn stored_paragraph_style_basics(&self, document: &Self::Document, style: u8) -> Result<crate::ParagraphStyleBasics, DocumentError>;

    #[cfg(windows)]
    fn match_paragraph_style_basics(
        &self, document: &Self::Document, expected: &crate::ParagraphStyleBasics, fonts: [&str; 7],
    ) -> Result<(), DocumentError>;

    /// A Jueony style package with the given paragraph style roots. `saved_format` is the bound file's format.
    #[cfg(windows)]
    fn export_portable_paragraph_styles(
        &self, document: &Self::Document, roots: &[u8], pair_only: bool, saved_format: Option<super::DocumentFormat>,
    ) -> Result<Vec<u8>, DocumentError>;

    /// A Jueony style package for one paragraph or character style.
    #[cfg(windows)]
    fn export_portable_styles(
        &self, document: &Self::Document, style: u8, saved_format: Option<super::DocumentFormat>,
    ) -> Result<Vec<u8>, DocumentError>;

    #[cfg(windows)]
    fn export_body_outline_binding(&self, document: &Self::Document, paragraph: crate::Paragraph) -> Result<Vec<u8>, DocumentError>;

    /// The outline level a portable binding gives one body paragraph, checked against this document.
    #[cfg(windows)]
    fn checked_body_outline_binding_level(
        &self, document: &Self::Document, paragraph: crate::Paragraph, bytes: &[u8],
    ) -> Result<u8, DocumentError>;
}
