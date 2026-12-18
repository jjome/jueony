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
    /// A blank document with optional paper and template font IDs. Defaults the template cannot
    /// take are an invalid range.
    fn create_with_defaults(
        &self, paper: Option<crate::SectionPageSetup>, font_ids: Option<[u16; 7]>,
    ) -> Result<Self::Document, DocumentError>;

    /// Whether bytes that failed to open are a native document that needs a password.
    #[cfg(windows)]
    fn is_password_protected(&self, bytes: &[u8]) -> bool;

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

    /// Every footnote of a direct table cell drawn on a page, in page order,
    /// when all footnotes on the page can be read whole.
    fn page_cell_footnote_views(
        &self, document: &Self::Document, page: u32,
    ) -> Result<Vec<crate::note_editing::CellFootnoteView>, DocumentError>;

    /// Every footnote of a cell of a table inside a table cell drawn on a page, in page order
    /// (its cell paragraph and the mark's byte there), when all footnotes on the page can be
    /// read whole.
    fn page_nested_cell_footnotes(
        &self, _document: &Self::Document, _page: u32,
    ) -> Result<Vec<(crate::NestedCellAddress, usize)>, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    /// Every footnote of a body text box drawn whole on a page, in page order,
    /// for text boxes that hold a single footnote.
    fn page_text_box_footnote_views(
        &self, document: &Self::Document, page: u32,
    ) -> Result<Vec<crate::note_editing::TextBoxFootnoteView>, DocumentError>;

    /// The text and paragraph style fingerprints of a two-paragraph header or footer on a page.
    fn two_paragraph_header_footer(
        &self, document: &Self::Document, page: u32, address: HeaderFooterAddress,
    ) -> Option<(String, [[u8; 32]; 2])>;

    /// The text and paragraph style fingerprints of a header or footer form on a page.
    fn header_footer_form(
        &self, document: &Self::Document, page: u32, address: HeaderFooterAddress,
    ) -> Option<(String, Vec<[u8; 32]>)>;

    /// The text and paragraph style fingerprints of a header or footer shown on a page.
    fn header_footer_view(
        &self, document: &Self::Document, page: u32, address: HeaderFooterAddress,
    ) -> Option<(String, Vec<[u8; 32]>)>;

    /// The single direct table and its stored SUM fields, read for a version comparison.
    fn comparison_source_sum_table<'a>(
        &self, document: &'a Self::Document, max_cells: usize,
    ) -> Option<crate::model::ComparisonSumTable<'a>>;

    /// UTF-8 byte range of the laid-out body line that holds the position on this page.
    #[cfg(windows)]
    fn body_line_range(&self, document: &Self::Document, page: u32, at: TextPosition) -> Option<std::ops::Range<usize>>;

    /// Unrounded width in DIPs from a body paragraph's first-line start to `at` on that line.
    #[cfg(windows)]
    fn first_line_advance(&self, _document: &Self::Document, _page: u32, _at: TextPosition) -> Option<f64> {
        None
    }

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

    /// N015: a direct child of a root body group under the point, of any shape kind.
    #[cfg(windows)]
    fn direct_group_shape_hit(
        &self, _document: &Self::Document, _page: u32, _x: f64, _y: f64,
    ) -> Option<crate::DirectGroupShapeHit> {
        None
    }

    #[cfg(windows)]
    fn nested_group_text_view(
        &self, document: &Self::Document, page: u32, x: f64, y: f64,
    ) -> Option<(crate::NestedGroupTextHit, String)>;

    /// N014: the line of a text box three or more group levels below a root body group.
    #[cfg(windows)]
    fn deep_group_text_view(
        &self, _document: &Self::Document, _page: u32, _x: f64, _y: f64,
    ) -> Option<(crate::DeepGroupTextHit, String)> {
        None
    }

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

    /// The stored shapes of one paragraph style, for the 스타일 dialog.
    fn paragraph_style_details(&self, _document: &Self::Document, _style: u8) -> Result<crate::ParagraphStyleDetails, DocumentError> {
        Err(DocumentError::Unsupported)
    }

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

/// What a same-format shadow copy proved before one floating PNG is placed like a character.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct InlinePngPlacementProof {
    /// UTF-8 byte of the picture's text anchor in its body paragraph.
    pub(crate) anchor_byte: usize,
    /// Stored width and height in HWPUNIT.
    pub(crate) size: (u32, u32),
}

/// Fingerprints, evidence and staged copies that a user approves before an edit or a file write.
/// The evidence types are opaque: the engine checks them again when the approval is used.
pub(crate) trait DocumentApprovals: DocumentEngine {
    type PaperPastePlan;
    type PngPageSource;
    type PngPageTransfer;
    type TableForm;
    type StoryForm;
    #[cfg(windows)]
    type HwpSumCopy;
    #[cfg(windows)]
    type HwpxRectangleCut;
    #[cfg(windows)]
    type HwpxTableCut;

    /// The largest saved HWP that a bound SUM copy reads.
    #[cfg(windows)]
    const HWP_SUM_SOURCE_LIMIT: u64;
    /// The largest saved HWPX package that a bound object cut reads.
    #[cfg(windows)]
    const HWPX_PACKAGE_LIMIT: u64;

    fn section_break_fingerprint(&self, document: &Self::Document, at: TextPosition) -> Result<[u8; 32], DocumentError>;

    fn section_merge_fingerprint(&self, document: &Self::Document, right: usize) -> Result<[u8; 32], DocumentError>;

    fn matching_body_weight_copy_format(
        &self, document: &Self::Document, source: crate::Paragraph, target: crate::Paragraph,
    ) -> bool;

    fn matching_cross_document_body_weight_copy_format(
        &self, target_document: &Self::Document, source_document: &Self::Document,
        source: crate::Paragraph, target: crate::Paragraph,
    ) -> bool;

    fn body_page_paper_source(&self, document: &Self::Document, page: u32) -> Result<crate::Paragraph, DocumentError>;

    fn preview_body_page_paper_paste(
        &self, target: &Self::Document, source: &Self::Document, source_page: u32, target_page: u32,
    ) -> Result<Self::PaperPastePlan, DocumentError>;

    /// Applies an approved paper paste after the engine checks the review again.
    fn apply_body_page_paper_paste(
        &self, target: &mut Self::Document, source: &Self::Document, source_page: u32, approved: &Self::PaperPastePlan,
    ) -> Result<TextPosition, DocumentError>;

    fn inspect_png_body_page(
        &self, document: &Self::Document, page: u32, owner: crate::BodyObjectAddress,
    ) -> Result<Self::PngPageSource, DocumentError>;

    fn append_png_body_page(
        &self, document: &mut Self::Document, source: &Self::PngPageSource, at: TextPosition,
    ) -> Result<TextPosition, DocumentError>;

    fn export_png_page_transfer(
        &self, document: &Self::Document, page: u32, owner: crate::BodyObjectAddress,
    ) -> Result<Self::PngPageTransfer, DocumentError>;

    fn check_png_page_transfer_target(
        &self, document: &Self::Document, evidence: &Self::PngPageTransfer, at: TextPosition,
    ) -> Result<(), DocumentError>;

    fn append_png_page_transfer(
        &self, document: &mut Self::Document, evidence: &Self::PngPageTransfer, at: TextPosition,
    ) -> Result<TextPosition, DocumentError>;

    fn flat_table_form(&self, document: &Self::Document) -> Result<Self::TableForm, DocumentError>;

    fn direct_story_form(&self, document: &Self::Document) -> Result<Self::StoryForm, DocumentError>;

    /// Proves on a same-format shadow copy of `saved` that the one floating PNG the editor showed
    /// can be placed inline and survives saving and reopening.
    fn prove_inline_png_placement(
        &self, saved: &[u8], format: super::DocumentFormat, owner: crate::BodyObjectAddress,
        shown_png: &[u8], shown_bounds: [f64; 4], text: &str,
    ) -> Option<InlinePngPlacementProof>;

    /// Creates a character style from a uniform body selection on a character-shape record of its own.
    fn create_owned_body_character_style(
        &self, document: &mut Self::Document, range: crate::TextRange, name: &str, link_selection: bool,
    ) -> Result<u8, DocumentError>;

    /// Imports a character style from another open document onto a record of its own.
    fn import_owned_character_style(
        &self, document: &mut Self::Document, source: &Self::Document, style: u8, name: &str,
    ) -> Result<u8, DocumentError>;

    /// Imports a checked portable character style onto a record of its own.
    #[cfg(windows)]
    fn import_owned_portable_character_style(
        &self, document: &mut Self::Document, styles: &crate::model::PortableStyles,
        saved_format: Option<super::DocumentFormat>,
    ) -> Result<u8, DocumentError>;

    /// Changes an owned character style definition and its linked text in one engine edit.
    fn set_character_style_definition(
        &self, document: &mut Self::Document, style: u8, definition: [u8; 32],
        change: crate::CharacterStyleDefinitionChange,
    ) -> Result<crate::CharacterStyleDefinitionEdit, DocumentError>;

    #[cfg(windows)]
    fn prepare_bound_hwp_sum_copy(
        &self, document: &Self::Document, source: &[u8], target: crate::CellParagraph,
    ) -> Result<Self::HwpSumCopy, DocumentError>;

    #[cfg(windows)]
    fn prepare_bound_hwpx_rectangle_cut(
        &self, document: &Self::Document, original_zip: &[u8], owner: crate::BodyObjectAddress,
    ) -> Result<Self::HwpxRectangleCut, DocumentError>;

    #[cfg(windows)]
    fn commit_bound_hwpx_rectangle_cut(
        &self, document: &mut Self::Document, cut: Self::HwpxRectangleCut, published: &crate::PlainRectangleFragment,
    ) -> Result<TextPosition, DocumentError>;

    #[cfg(windows)]
    fn prepare_bound_hwpx_table_cut(
        &self, document: &Self::Document, original_zip: &[u8], table: TableAddress,
    ) -> Result<Self::HwpxTableCut, DocumentError>;

    #[cfg(windows)]
    fn commit_bound_hwpx_table_cut(
        &self, document: &mut Self::Document, cut: Self::HwpxTableCut, published: &crate::PlainTableFragment,
    ) -> Result<TextPosition, DocumentError>;

    /// Replaces the script of one inline equation, or deletes it when `script` is None.
    #[cfg(windows)]
    fn replace_inline_equation_script(
        &self, document: &mut Self::Document, format: super::DocumentFormat, page: u32, owner: crate::BodyObjectAddress,
        original: &str, script: Option<&str>,
    ) -> Result<bool, DocumentError>;

    #[cfg(windows)]
    fn replace_group_text_line(
        &self, document: &mut Self::Document, format: super::DocumentFormat, point: (f64, f64),
        hit: &crate::DirectGroupTextHit, original: &str, replacement: &str,
    ) -> Result<bool, DocumentError>;

    /// One verified line two group levels below a root body group.
    #[cfg(windows)]
    fn replace_nested_group_text_line(
        &self, _document: &mut Self::Document, _format: super::DocumentFormat, _point: (f64, f64),
        _hit: &crate::NestedGroupTextHit, _original: &str, _replacement: &str,
    ) -> Result<bool, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    /// One verified line three or more group levels below a root body group.
    #[cfg(windows)]
    fn replace_deep_group_text_line(
        &self, _document: &mut Self::Document, _format: super::DocumentFormat, _point: (f64, f64),
        _hit: &crate::DeepGroupTextHit, _original: &str, _replacement: &str,
    ) -> Result<bool, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    /// A detached HWPX review copy with one blank direct story in its second section.
    #[cfg(windows)]
    fn encode_blank_story_review_copy(
        &self, source: &[u8], kind: crate::HeaderFooterKind,
    ) -> Result<Option<Vec<u8>>, DocumentError>;

    /// A separate password-protected copy of an open document, checked by reopening it.
    #[cfg(windows)]
    fn encode_password_protected_copy(
        &self, document: &Self::Document, format: super::DocumentFormat, password: &[u8],
    ) -> Result<Vec<u8>, DocumentError>;
}
