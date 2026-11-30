//! The rhwp-wrap implementations of the query contracts that extend `DocumentEngine`.
//!
//! Most methods forward to the adapter's associated functions of the same name. A path such as
//! `RhwpWrap::body_line_range` names the inherent function, which Rust prefers to the trait
//! method, so each forward runs the translation the host used to call directly.

use super::*;
use crate::contracts::DocumentReads;

impl DocumentReads for RhwpWrap {
    fn body_span_text(
        &self, document: &Document, start: TextPosition, end: TextPosition, cut: bool,
    ) -> Result<String, DocumentError> {
        RhwpWrap::body_span_text(document, start, end, cut)
    }

    fn read_body_section_projection(
        &self, document: &Document, page: u32, start: TextPosition, end: TextPosition,
    ) -> Result<(String, Vec<crate::CellSearchFragment>), DocumentError> {
        RhwpWrap::read_body_section_projection(document, page, start, end)
    }

    fn single_section_body_edge(&self, document: &Document, end: bool) -> Option<TextPosition> {
        document.single_section_body_edge(end).map(app_position)
    }

    fn body_document_edge(&self, document: &Document, end: bool) -> Option<TextPosition> {
        document.body_document_edge(end).map(app_position)
    }

    fn page_after_caret(
        &self, document: &Document, at: TextPosition, displayed: u32,
    ) -> Result<(Option<BodyCaretRect>, PageLayout), DocumentError> {
        RhwpWrap::page_after_caret(document, at, displayed)
    }

    fn a036_hwp_empty_tail(&self, document: &Document, table: TableAddress) -> bool {
        document.a036_hwp_empty_tail(engine_table(table))
    }

    fn a038_hwp_empty_tail(&self, document: &Document, table: TableAddress) -> bool {
        document.a038_hwp_empty_tail(engine_table(table))
    }

    fn two_paragraph_footnote_view(
        &self, document: &Document, page: u32, address: BodyNoteAddress,
    ) -> Result<Option<String>, DocumentError> {
        RhwpWrap::two_paragraph_footnote_view(document, page, address)
    }

    fn three_paragraph_footnote_view(
        &self, document: &Document, page: u32, address: BodyNoteAddress,
    ) -> Result<String, DocumentError> {
        RhwpWrap::three_paragraph_footnote_view(document, page, address)
    }

    fn extended_root_footnote_view(
        &self, document: &Document, page: u32, address: BodyNoteAddress,
    ) -> Result<String, DocumentError> {
        RhwpWrap::extended_root_footnote_view(document, page, address)
    }

    fn four_paragraph_footnote_view(
        &self, document: &Document, page: u32, address: BodyNoteAddress,
    ) -> Result<String, DocumentError> {
        RhwpWrap::four_paragraph_footnote_view(document, page, address)
    }

    fn two_paragraph_header_footer(
        &self, document: &Document, page: u32, address: HeaderFooterAddress,
    ) -> Option<(String, [[u8; 32]; 2])> {
        RhwpWrap::two_paragraph_header_footer(document, page, address)
    }

    fn header_footer_form(
        &self, document: &Document, page: u32, address: HeaderFooterAddress,
    ) -> Option<(String, Vec<[u8; 32]>)> {
        RhwpWrap::header_footer_form(document, page, address)
    }

    fn comparison_source_sum_table<'a>(
        &self, document: &'a Document, max_cells: usize,
    ) -> Option<crate::model::ComparisonSumTable<'a>> {
        RhwpWrap::comparison_source_sum_table(document, max_cells)
    }

    #[cfg(windows)]
    fn body_line_range(&self, document: &Document, page: u32, at: TextPosition) -> Option<Range<usize>> {
        RhwpWrap::body_line_range(document, page, at)
    }

    #[cfg(windows)]
    fn visible_body_line_end(
        &self, document: &Document, page: u32, at: TextPosition,
    ) -> Option<(Range<usize>, Option<BodyCaretRect>)> {
        RhwpWrap::visible_body_line_end(document, page, at)
    }

    #[cfg(windows)]
    fn viewport_body_line(
        &self, document: &Document, page: u32, viewport: [f64; 4], end: bool,
    ) -> Option<(TextPosition, usize, Option<BodyCaretRect>)> {
        RhwpWrap::viewport_body_line(document, page, viewport, end)
    }

    #[cfg(windows)]
    fn group_text_hit(&self, document: &Document, page: u32, x: f64, y: f64) -> Option<crate::GroupTextHit> {
        RhwpWrap::group_text_hit(document, page, x, y)
    }

    #[cfg(windows)]
    fn nested_group_text_hit(
        &self, document: &Document, page: u32, x: f64, y: f64,
    ) -> Option<crate::NestedGroupTextHit> {
        RhwpWrap::nested_group_text_hit(document, page, x, y)
    }

    #[cfg(windows)]
    fn direct_group_text_hit(
        &self, document: &Document, page: u32, x: f64, y: f64,
    ) -> Option<crate::DirectGroupTextHit> {
        RhwpWrap::direct_group_text_hit(document, page, x, y)
    }

    #[cfg(windows)]
    fn nested_group_text_view(
        &self, document: &Document, page: u32, x: f64, y: f64,
    ) -> Option<(crate::NestedGroupTextHit, String)> {
        RhwpWrap::nested_group_text_view(document, page, x, y)
    }

    #[cfg(windows)]
    fn direct_group_text_view(
        &self, document: &Document, page: u32, x: f64, y: f64,
    ) -> Option<(crate::DirectGroupTextHit, String)> {
        RhwpWrap::direct_group_text_view(document, page, x, y)
    }

    #[cfg(windows)]
    fn verify_table_title_layout(&self, document: &Document, table: TableAddress, page: u32) -> Result<(), DocumentError> {
        document.verify_table_title_layout(engine_table(table), page).map_err(|_| DocumentError::Unsupported)
    }

    #[cfg(windows)]
    fn root_footnote_story_evidence(
        &self, document: &Document, address: BodyNoteAddress,
    ) -> Option<crate::story_evidence::StoryEvidence> {
        RhwpWrap::root_footnote_story_evidence(document, address)
    }

    #[cfg(windows)]
    fn header_footer_story_evidence(
        &self, document: &Document, address: HeaderFooterAddress,
    ) -> Option<crate::story_evidence::StoryEvidence> {
        RhwpWrap::header_footer_story_evidence(document, address)
    }
}

impl crate::contracts::DocumentStyleReads for RhwpWrap {
    type SumRefreshPlan = StoredSumPlan;

    fn preview_stored_sum_refresh(
        &self, document: &Document, source: CellParagraph, include_average: bool,
    ) -> Result<StoredSumPlan, DocumentError> {
        RhwpWrap::preview_stored_sum_refresh(document, source, include_average)
    }

    fn preview_stored_formula_edit(
        &self, document: &Document, source: CellParagraph, expression: &str, format: &str,
    ) -> Result<StoredSumPlan, DocumentError> {
        RhwpWrap::preview_stored_formula_edit(document, source, expression, format)
    }

    fn stored_formula_parts<'a>(&self, document: &'a Document, source: CellParagraph) -> Option<(&'a str, &'a str, &'a str)> {
        RhwpWrap::stored_formula_parts(document, source)
    }

    fn stored_table_formula<'a>(&self, document: &'a Document, source: CellParagraph) -> Option<&'a str> {
        RhwpWrap::stored_table_formula(document, source)
    }

    fn character_style_link(&self, document: &Document, style: u8) -> Result<crate::CharacterStyleLink, DocumentError> {
        RhwpWrap::character_style_link(document, style)
    }

    #[cfg(windows)]
    fn paragraph_style_owners(&self, document: &Document, style: u8) -> Result<crate::ParagraphStyleOwners, DocumentError> {
        RhwpWrap::paragraph_style_owners(document, style)
    }

    #[cfg(windows)]
    fn paragraph_style_shape_ids(&self, document: &Document, style: u8) -> Result<(u16, u16), DocumentError> {
        RhwpWrap::paragraph_style_shape_ids(document, style)
    }

    #[cfg(windows)]
    fn merged_primary_paragraph_shape_ids(&self, document: &Document, target: CellParagraph) -> Result<(u8, u16, u32), DocumentError> {
        merged_primary_paragraph_shape_ids(document, target)
    }

    #[cfg(windows)]
    fn inline_png_view_stamp(
        &self, document: &Document, owner: BodyObjectAddress,
    ) -> Option<(crate::view_preferences::DocumentContentFingerprint, PageLength, PageLength)> {
        RhwpWrap::inline_png_view_stamp(document, owner)
    }

    #[cfg(windows)]
    fn stored_paragraph_style_basics(&self, document: &Document, style: u8) -> Result<crate::ParagraphStyleBasics, DocumentError> {
        RhwpWrap::stored_paragraph_style_basics(document, style)
    }

    #[cfg(windows)]
    fn match_paragraph_style_basics(
        &self, document: &Document, expected: &crate::ParagraphStyleBasics, fonts: [&str; 7],
    ) -> Result<(), DocumentError> {
        RhwpWrap::match_paragraph_style_basics(document, expected, fonts)
    }

    #[cfg(windows)]
    fn export_portable_paragraph_styles(
        &self, document: &Document, roots: &[u8], pair_only: bool, saved_format: Option<DocumentFormat>,
    ) -> Result<Vec<u8>, DocumentError> {
        RhwpWrap::export_portable_paragraph_styles(document, roots, pair_only, saved_format)
    }

    #[cfg(windows)]
    fn export_portable_styles(&self, document: &Document, style: u8, saved_format: Option<DocumentFormat>) -> Result<Vec<u8>, DocumentError> {
        RhwpWrap::export_portable_styles(document, style, saved_format)
    }

    #[cfg(windows)]
    fn export_body_outline_binding(&self, document: &Document, paragraph: Paragraph) -> Result<Vec<u8>, DocumentError> {
        RhwpWrap::export_body_outline_binding(document, paragraph)
    }

    #[cfg(windows)]
    fn checked_body_outline_binding_level(&self, document: &Document, paragraph: Paragraph, bytes: &[u8]) -> Result<u8, DocumentError> {
        RhwpWrap::checked_body_outline_binding_level(document, paragraph, bytes)
    }
}
