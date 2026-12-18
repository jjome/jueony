//! The rhwp-wrap implementations of the query contracts that extend `DocumentEngine`.
//!
//! Most methods forward to the adapter's associated functions of the same name. A path such as
//! `RhwpWrap::body_line_range` names the inherent function, which Rust prefers to the trait
//! method, so each forward runs the translation the host used to call directly.

use super::*;
use crate::contracts::DocumentReads;

impl DocumentReads for RhwpWrap {
    fn create_with_defaults(
        &self, paper: Option<SectionPageSetup>, font_ids: Option<[u16; 7]>,
    ) -> Result<Document, DocumentError> {
        Ok(engine_calls::BlankTemplate::with_defaults(paper, font_ids)?.into_document())
    }

    #[cfg(windows)]
    fn is_password_protected(&self, bytes: &[u8]) -> bool {
        protected_format::is_password_protected(bytes)
    }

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

    fn page_cell_footnote_views(
        &self, document: &Document, page: u32,
    ) -> Result<Vec<crate::note_editing::CellFootnoteView>, DocumentError> {
        RhwpWrap::page_cell_footnote_views(document, page)
    }

    fn page_nested_cell_footnotes(
        &self, document: &Document, page: u32,
    ) -> Result<Vec<(crate::NestedCellAddress, usize)>, DocumentError> {
        RhwpWrap::page_nested_cell_footnotes(document, page)
    }

    fn page_text_box_footnote_views(
        &self, document: &Document, page: u32,
    ) -> Result<Vec<crate::note_editing::TextBoxFootnoteView>, DocumentError> {
        RhwpWrap::page_text_box_footnote_views(document, page)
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

    fn header_footer_view(
        &self, document: &Document, page: u32, address: HeaderFooterAddress,
    ) -> Option<(String, Vec<[u8; 32]>)> {
        RhwpWrap::header_footer_view(document, page, address)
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
    fn first_line_advance(&self, document: &Document, page: u32, at: TextPosition) -> Option<f64> {
        RhwpWrap::first_line_advance(document, page, at)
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
    fn direct_group_shape_hit(
        &self, document: &Document, page: u32, x: f64, y: f64,
    ) -> Option<crate::DirectGroupShapeHit> {
        RhwpWrap::direct_group_shape_hit(document, page, x, y)
    }

    #[cfg(windows)]
    fn nested_group_text_view(
        &self, document: &Document, page: u32, x: f64, y: f64,
    ) -> Option<(crate::NestedGroupTextHit, String)> {
        RhwpWrap::nested_group_text_view(document, page, x, y)
    }

    #[cfg(windows)]
    fn deep_group_text_view(
        &self, document: &Document, page: u32, x: f64, y: f64,
    ) -> Option<(crate::DeepGroupTextHit, String)> {
        RhwpWrap::deep_group_text_view(document, page, x, y)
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

    fn paragraph_style_details(&self, document: &Document, style: u8) -> Result<crate::ParagraphStyleDetails, DocumentError> {
        RhwpWrap::paragraph_style_details(document, style)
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

impl crate::contracts::DocumentApprovals for RhwpWrap {
    type PaperPastePlan = engine_calls::BodyPagePaperPastePlan;
    type PngPageSource = engine_calls::PngBodyPageSource;
    type PngPageTransfer = engine_calls::PngBodyPageTransfer;
    type TableForm = form_projection::TableFormProjection;
    type StoryForm = form_projection::StoryFormProjection;
    #[cfg(windows)]
    type HwpSumCopy = BoundHwpSumCopy;
    #[cfg(windows)]
    type HwpxRectangleCut = BoundHwpxRectangleCut;
    #[cfg(windows)]
    type HwpxTableCut = BoundHwpxTableCut;

    #[cfg(windows)]
    const HWP_SUM_SOURCE_LIMIT: u64 = BoundHwpSumCopy::MAX_SOURCE_BYTES;
    #[cfg(windows)]
    const HWPX_PACKAGE_LIMIT: u64 = RhwpWrap::HWPX_RECTANGLE_ZIP_LIMIT;

    fn section_break_fingerprint(&self, document: &Document, at: TextPosition) -> Result<[u8; 32], DocumentError> {
        RhwpWrap::section_break_fingerprint(document, at)
    }

    fn section_merge_fingerprint(&self, document: &Document, right: usize) -> Result<[u8; 32], DocumentError> {
        RhwpWrap::section_merge_fingerprint(document, right)
    }

    fn matching_body_weight_copy_format(&self, document: &Document, source: Paragraph, target: Paragraph) -> bool {
        RhwpWrap::matching_body_weight_copy_format(document, source, target)
    }

    fn matching_cross_document_body_weight_copy_format(
        &self, target_document: &Document, source_document: &Document, source: Paragraph, target: Paragraph,
    ) -> bool {
        RhwpWrap::matching_cross_document_body_weight_copy_format(target_document, source_document, source, target)
    }

    fn body_page_paper_source(&self, document: &Document, page: u32) -> Result<Paragraph, DocumentError> {
        RhwpWrap::body_page_paper_source(document, page)
    }

    fn preview_body_page_paper_paste(
        &self, target: &Document, source: &Document, source_page: u32, target_page: u32,
    ) -> Result<engine_calls::BodyPagePaperPastePlan, DocumentError> {
        RhwpWrap::preview_body_page_paper_paste(target, source, source_page, target_page)
    }

    fn apply_body_page_paper_paste(
        &self, target: &mut Document, source: &Document, source_page: u32, approved: &engine_calls::BodyPagePaperPastePlan,
    ) -> Result<TextPosition, DocumentError> {
        RhwpWrap::apply_body_page_paper_paste(target, source, source_page, approved)
    }

    fn inspect_png_body_page(
        &self, document: &Document, page: u32, owner: BodyObjectAddress,
    ) -> Result<engine_calls::PngBodyPageSource, DocumentError> {
        RhwpWrap::inspect_png_body_page(document, page, owner)
    }

    fn append_png_body_page(
        &self, document: &mut Document, source: &engine_calls::PngBodyPageSource, at: TextPosition,
    ) -> Result<TextPosition, DocumentError> {
        RhwpWrap::append_png_body_page(document, source, at)
    }

    fn export_png_page_transfer(
        &self, document: &Document, page: u32, owner: BodyObjectAddress,
    ) -> Result<engine_calls::PngBodyPageTransfer, DocumentError> {
        RhwpWrap::export_png_page_transfer(document, page, owner)
    }

    fn check_png_page_transfer_target(
        &self, document: &Document, evidence: &engine_calls::PngBodyPageTransfer, at: TextPosition,
    ) -> Result<(), DocumentError> {
        RhwpWrap::check_png_page_transfer_target(document, evidence, at)
    }

    fn append_png_page_transfer(
        &self, document: &mut Document, evidence: &engine_calls::PngBodyPageTransfer, at: TextPosition,
    ) -> Result<TextPosition, DocumentError> {
        RhwpWrap::append_png_page_transfer(document, evidence, at)
    }

    fn flat_table_form(&self, document: &Document) -> Result<form_projection::TableFormProjection, DocumentError> {
        RhwpWrap::flat_table_form(document)
    }

    fn direct_story_form(&self, document: &Document) -> Result<form_projection::StoryFormProjection, DocumentError> {
        RhwpWrap::direct_story_form(document)
    }

    fn prove_inline_png_placement(
        &self, saved: &[u8], format: DocumentFormat, owner: BodyObjectAddress,
        shown_png: &[u8], shown_bounds: [f64; 4], text: &str,
    ) -> Option<crate::contracts::InlinePngPlacementProof> {
        RhwpWrap::prove_inline_png_placement(saved, format, owner, shown_png, shown_bounds, text)
    }

    fn create_owned_body_character_style(
        &self, document: &mut Document, range: TextRange, name: &str, link_selection: bool,
    ) -> Result<u8, DocumentError> {
        RhwpWrap::create_owned_body_character_style(document, range, name, link_selection)
    }

    fn import_owned_character_style(
        &self, document: &mut Document, source: &Document, style: u8, name: &str,
    ) -> Result<u8, DocumentError> {
        RhwpWrap::import_owned_character_style(document, source, style, name)
    }

    #[cfg(windows)]
    fn import_owned_portable_character_style(
        &self, document: &mut Document, styles: &crate::model::PortableStyles, saved_format: Option<DocumentFormat>,
    ) -> Result<u8, DocumentError> {
        RhwpWrap::import_owned_portable_character_style(document, styles, saved_format)
    }

    fn set_character_style_definition(
        &self, document: &mut Document, style: u8, definition: [u8; 32], change: crate::CharacterStyleDefinitionChange,
    ) -> Result<crate::CharacterStyleDefinitionEdit, DocumentError> {
        RhwpWrap::set_character_style_definition(document, style, definition, change)
    }

    #[cfg(windows)]
    fn prepare_bound_hwp_sum_copy(&self, document: &Document, source: &[u8], target: CellParagraph) -> Result<BoundHwpSumCopy, DocumentError> {
        RhwpWrap::prepare_bound_hwp_sum_copy(document, source, target)
    }

    #[cfg(windows)]
    fn prepare_bound_hwpx_rectangle_cut(
        &self, document: &Document, original_zip: &[u8], owner: BodyObjectAddress,
    ) -> Result<BoundHwpxRectangleCut, DocumentError> {
        RhwpWrap::prepare_bound_hwpx_rectangle_cut(document, original_zip, owner)
    }

    #[cfg(windows)]
    fn commit_bound_hwpx_rectangle_cut(
        &self, document: &mut Document, cut: BoundHwpxRectangleCut, published: &crate::PlainRectangleFragment,
    ) -> Result<TextPosition, DocumentError> {
        RhwpWrap::commit_bound_hwpx_rectangle_cut(document, cut, published)
    }

    #[cfg(windows)]
    fn prepare_bound_hwpx_table_cut(
        &self, document: &Document, original_zip: &[u8], table: TableAddress,
    ) -> Result<BoundHwpxTableCut, DocumentError> {
        RhwpWrap::prepare_bound_hwpx_table_cut(document, original_zip, table)
    }

    #[cfg(windows)]
    fn commit_bound_hwpx_table_cut(
        &self, document: &mut Document, cut: BoundHwpxTableCut, published: &crate::PlainTableFragment,
    ) -> Result<TextPosition, DocumentError> {
        RhwpWrap::commit_bound_hwpx_table_cut(document, cut, published)
    }

    #[cfg(windows)]
    fn replace_inline_equation_script(
        &self, document: &mut Document, format: DocumentFormat, page: u32, owner: BodyObjectAddress,
        original: &str, script: Option<&str>,
    ) -> Result<bool, DocumentError> {
        RhwpWrap::replace_inline_equation_script(document, format, page, owner, original, script)
    }

    #[cfg(windows)]
    fn replace_group_text_line(
        &self, document: &mut Document, format: DocumentFormat, point: (f64, f64),
        hit: &crate::DirectGroupTextHit, original: &str, replacement: &str,
    ) -> Result<bool, DocumentError> {
        RhwpWrap::replace_group_text_line(document, format, point, hit, original, replacement)
    }

    #[cfg(windows)]
    fn replace_nested_group_text_line(
        &self, document: &mut Document, format: DocumentFormat, point: (f64, f64),
        hit: &crate::NestedGroupTextHit, original: &str, replacement: &str,
    ) -> Result<bool, DocumentError> {
        RhwpWrap::replace_nested_group_text_line(document, format, point, hit, original, replacement)
    }

    #[cfg(windows)]
    fn replace_deep_group_text_line(
        &self, document: &mut Document, format: DocumentFormat, point: (f64, f64),
        hit: &crate::DeepGroupTextHit, original: &str, replacement: &str,
    ) -> Result<bool, DocumentError> {
        RhwpWrap::replace_deep_group_text_line(document, format, point, hit, original, replacement)
    }

    #[cfg(windows)]
    fn encode_blank_story_review_copy(&self, source: &[u8], kind: HeaderFooterKind) -> Result<Option<Vec<u8>>, DocumentError> {
        RhwpWrap::encode_blank_story_review_copy(source, kind)
    }

    #[cfg(windows)]
    fn encode_password_protected_copy(&self, document: &Document, format: DocumentFormat, password: &[u8]) -> Result<Vec<u8>, DocumentError> {
        protected_format::encode_protected_copy(document, format, password)
    }
}
