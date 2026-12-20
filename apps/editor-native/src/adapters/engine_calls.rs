//! Wrapper calls that the host, the services and app modules used to make directly.
//!
//! Each entry takes and returns Jueony values, so its caller no longer names a wrapper type.
//! Translation helpers stay private to the adapter in the parent module.

use super::*;

/// `part` of the document in `bytes` as a file of its own; on any thread.
pub fn document_copy(bytes: &[u8], part: &crate::CopyPart, format: DocumentFormat) -> Option<Vec<u8>> {
    crate::contracts::DocumentEngine::document_copy(&RhwpWrap, bytes, part, format)
}

/// The document in `bytes` as HWPX with its drawing objects, charts, 글맵시, OLE objects, groups and
/// 양식 개체 as pictures, and how many there were; none when it has none. On any thread.
pub(crate) fn objects_as_pictures(bytes: &[u8]) -> Option<(Vec<u8>, usize)> {
    rhwp_wrap::objects_as_pictures(bytes)
}

/// The streams `names` of a compound file, as Word 97-2003 documents are; none when it is not one.
pub(crate) fn compound_streams(bytes: &[u8], names: &[&str]) -> Option<Vec<Option<Vec<u8>>>> {
    rhwp_wrap::compound_streams(bytes, names)
}

/// 번역: the text of every paragraph of the document in `bytes`, in the parts it goes back in between
/// its objects, fields and 글자 모양.
pub fn translation_texts(bytes: &[u8]) -> Option<Vec<Vec<String>>> {
    rhwp_wrap::translation_texts(bytes)
}

/// The document in `bytes` as HWPX with `texts` in place of what [`translation_texts`] gave; with
/// `on_new_line` a clipboard piece starts with a paragraph of its own.
pub fn translated_document(bytes: &[u8], texts: &[Option<Vec<String>>], on_new_line: bool) -> Option<Vec<u8>> {
    rhwp_wrap::translated_document(bytes, texts, on_new_line)
}

/// Whether opening a document reads the outside files its linked pictures name.
pub fn read_linked_pictures_on_open(free: bool, forget: bool) {
    rhwp_wrap::read_linked_pictures_on_open(free, forget);
}

/// A blank document that only resolves new-document defaults: its paper and its font declarations.
pub(crate) struct BlankTemplate(Document);

// The profile settings that read the template's fonts are built for Windows only.
#[cfg_attr(not(windows), allow(dead_code))]
impl BlankTemplate {
    /// The unmodified blank template of this build.
    pub(crate) fn new() -> Result<Self, DocumentError> {
        rhwp_wrap::new_document(NewDocument::default()).map(Self).map_err(|_| DocumentError::EngineFailure)
    }

    /// The blank template with optional paper and template font IDs applied.
    /// Defaults the template cannot take are an invalid range, as for an edit.
    pub(crate) fn with_defaults(
        paper: Option<SectionPageSetup>, font_ids: Option<[u16; 7]>,
    ) -> Result<Self, DocumentError> {
        rhwp_wrap::new_document_with_defaults(paper.map(engine_page_setup), font_ids)
            .map(Self)
            .map_err(|_| DocumentError::InvalidRange)
    }

    /// Font IDs at the start of the first body paragraph, in the template's native language order.
    pub(crate) fn body_font_ids(&self) -> Result<[u16; 7], DocumentError> {
        let start = rhwp_wrap::TextPosition { paragraph: BodyParagraph { section: 0, paragraph: 0 }, byte: 0 };
        self.0.body_font_ids_at(start).map_err(character_query_error)
    }

    /// Declared faces of one language slot as stored ID and name pairs.
    pub(crate) fn font_declarations(&self, language: usize) -> Result<Vec<(u16, String)>, DocumentError> {
        self.0.font_declarations(language).map_err(edit_error)
    }

    /// Hands the prepared blank document to the editing service as a new engine document.
    pub(crate) fn into_document(self) -> Document {
        self.0
    }
}

/// Engine-owned evidence for one reviewed body-page paste that also carries the page's paper.
#[derive(Debug)]
pub(crate) struct BodyPagePaperPastePlan(rhwp_wrap::BodyPagePaperPaste);

impl BodyPagePaperPastePlan {
    pub(crate) fn target_page(&self) -> u32 { self.0.target_page() }
    pub(crate) fn source_text(&self) -> &str { self.0.source_text() }
    pub(crate) fn restores_target_paper(&self) -> bool { self.0.restores_target_paper() }
}

impl RhwpWrap {
    /// Read-only review of inserting a different-paper body page after the exact target page.
    pub(crate) fn preview_body_page_paper_paste(
        target: &Document, source: &Document, source_page: u32, target_page: u32,
    ) -> Result<BodyPagePaperPastePlan, DocumentError> {
        target.preview_body_page_paper_paste(source, source_page, target_page)
            .map(BodyPagePaperPastePlan)
            .map_err(|_| DocumentError::Unsupported)
    }

    /// Revalidates the approved review against both documents and applies it atomically.
    /// A review that no longer matches is stale, not a range error.
    pub(crate) fn apply_body_page_paper_paste(
        target: &mut Document, source: &Document, source_page: u32, approved: &BodyPagePaperPastePlan,
    ) -> Result<TextPosition, DocumentError> {
        target.apply_body_page_paper_paste(source, source_page, &approved.0)
            .map(app_position)
            .map_err(|error| match error {
                EditDocumentError::InvalidRange => DocumentError::StaleVersion,
                EditDocumentError::UnsupportedContent => DocumentError::Unsupported,
                _ => DocumentError::EngineFailure,
            })
    }
}

/// Engine-owned identity of one complete plain body page carrying a single embedded direct PNG.
#[derive(Debug)]
pub(crate) struct PngBodyPageSource(rhwp_wrap::SinglePngBodyPage);

impl PngBodyPageSource {
    /// Text of the page's complete body paragraph.
    pub(crate) fn text(&self) -> &str { &self.0.text }
    /// Section that owns the PNG's anchor paragraph.
    pub(crate) fn section(&self) -> usize { self.0.owner.anchor.section }
}

impl RhwpWrap {
    pub(crate) fn inspect_png_body_page(
        document: &Document, page: u32, owner: BodyObjectAddress,
    ) -> Result<PngBodyPageSource, DocumentError> {
        document.inspect_single_png_body_page(page, picture_address(owner))
            .map(PngBodyPageSource)
            .map_err(|_| DocumentError::Unsupported)
    }

    /// Appends the approved paragraph and PNG on a new final page in one transaction.
    pub(crate) fn append_png_body_page(
        document: &mut Document, source: &PngBodyPageSource, at: TextPosition,
    ) -> Result<TextPosition, DocumentError> {
        document.append_single_png_body_page(&source.0, engine_position(at))
            .map(app_position)
            .map_err(png_page_error)
    }
}

/// Engine-owned evidence for moving one PNG body page into another open document.
/// Equal evidence means the source page, its formatting and its projection are unchanged.
#[derive(Debug, PartialEq)]
pub(crate) struct PngBodyPageTransfer(rhwp_wrap::PortablePngBodyPage);

impl PngBodyPageTransfer {
    pub(crate) fn is_two_paragraph(&self) -> bool { self.0.is_two_paragraph() }
}

impl RhwpWrap {
    pub(crate) fn export_png_page_transfer(
        document: &Document, page: u32, owner: BodyObjectAddress,
    ) -> Result<PngBodyPageTransfer, DocumentError> {
        document.export_png_body_page(page, picture_address(owner))
            .map(PngBodyPageTransfer)
            .map_err(|_| DocumentError::Unsupported)
    }

    /// Whether the destination caret can take the exported page without changing its layout.
    pub(crate) fn check_png_page_transfer_target(
        document: &Document, evidence: &PngBodyPageTransfer, at: TextPosition,
    ) -> Result<(), DocumentError> {
        document.check_portable_png_body_page(&evidence.0, engine_position(at))
            .map_err(|_| DocumentError::Unsupported)
    }

    /// Appends the exported page at the destination caret in one transaction.
    pub(crate) fn append_png_page_transfer(
        document: &mut Document, evidence: &PngBodyPageTransfer, at: TextPosition,
    ) -> Result<TextPosition, DocumentError> {
        document.append_portable_png_body_page(&evidence.0, engine_position(at))
            .map(app_position)
            .map_err(png_page_error)
    }
}

fn png_page_error(error: EditDocumentError) -> DocumentError {
    match error {
        EditDocumentError::UnsupportedContent => DocumentError::Unsupported,
        EditDocumentError::InvalidRange => DocumentError::InvalidRange,
        _ => DocumentError::EngineFailure,
    }
}

impl RhwpWrap {
    /// Plain text of an ordered body span. The cut form also requires that one edit can join the range.
    pub(crate) fn body_span_text(
        document: &Document, start: TextPosition, end: TextPosition, cut: bool,
    ) -> Result<String, DocumentError> {
        let (start, end) = (engine_position(start), engine_position(end));
        let text = if cut { document.body_span_cut_text(start, end) } else { document.body_span_plain_text(start, end) };
        text.map_err(edit_error)
    }

    /// Read-only text and highlight fragments for ordered endpoints in different sections.
    pub(crate) fn read_body_section_projection(
        document: &Document, page: u32, start: TextPosition, end: TextPosition,
    ) -> Result<(String, Vec<crate::CellSearchFragment>), DocumentError> {
        let read = document.read_body_section_span(engine_position(start), engine_position(end)).map_err(edit_error)?;
        let fragments = read.fragments(page).map_err(edit_error)?;
        Ok((read.plain_text(), fragments.into_iter().map(app_search_fragment).collect()))
    }
}

#[cfg(windows)]
impl RhwpWrap {
    /// UTF-8 byte range of the laid-out body line that holds the position on this page.
    pub(crate) fn body_line_range(document: &Document, page: u32, at: TextPosition) -> Option<Range<usize>> {
        document.body_line_range(page, engine_position(at))
    }

    /// Unrounded width in DIPs from the paragraph's first-line start to `at` on that line.
    pub(crate) fn first_line_advance(document: &Document, page: u32, at: TextPosition) -> Option<f64> {
        document.first_line_advance(page, engine_position(at))
    }

    /// The visible source line and its wrapped trailing caret, when the layout verifies it.
    pub(crate) fn visible_body_line_end(
        document: &Document, page: u32, at: TextPosition,
    ) -> Option<(Range<usize>, Option<BodyCaretRect>)> {
        let (range, caret) = document.visible_body_line_end(page, engine_position(at))?;
        Some((range, caret.map(app_caret)))
    }

    /// First or last complete ordinary body line inside a page-local viewport of x, y, width and height.
    pub(crate) fn viewport_body_line(
        document: &Document, page: u32, viewport: [f64; 4], end: bool,
    ) -> Option<(TextPosition, usize, Option<BodyCaretRect>)> {
        let [x, y, width, height] = viewport;
        let (target, start, affinity) = document.viewport_body_line(page, rhwp_wrap::Rect { x, y, width, height }, end)?;
        Some((app_position(target), start, affinity.map(app_caret)))
    }
}

impl RhwpWrap {
    /// Fingerprint of the body section and caret that a section break approval was shown for.
    pub(crate) fn section_break_fingerprint(document: &Document, at: TextPosition) -> Result<[u8; 32], DocumentError> {
        document.section_break_fingerprint(engine_position(at)).map_err(section_boundary_error)
    }

    /// Fingerprint of two adjacent sections and their boundary, addressed by the right section.
    pub(crate) fn section_merge_fingerprint(document: &Document, right: usize) -> Result<[u8; 32], DocumentError> {
        document.section_merge_fingerprint(right).map_err(section_boundary_error)
    }
}

fn section_boundary_error(error: EditDocumentError) -> DocumentError {
    match error {
        EditDocumentError::InvalidRange | EditDocumentError::ParagraphNotFound => DocumentError::InvalidRange,
        EditDocumentError::UnsupportedContent => DocumentError::Unsupported,
        _ => DocumentError::EngineFailure,
    }
}

impl RhwpWrap {
    /// Whether two paragraphs of one document share the shape and named style a weight copy needs.
    /// Every wrapper refusal is the same answer: the copy is not supported.
    pub(crate) fn matching_body_weight_copy_format(document: &Document, source: Paragraph, target: Paragraph) -> bool {
        document.matching_body_weight_copy_format(body_paragraph(source), body_paragraph(target)) == Ok(true)
    }

    /// The same check when the source paragraph lives in another open document.
    pub(crate) fn matching_cross_document_body_weight_copy_format(
        target_document: &Document, source_document: &Document, source: Paragraph, target: Paragraph,
    ) -> bool {
        target_document.matching_cross_document_body_weight_copy_format(
            source_document, body_paragraph(source), body_paragraph(target),
        ) == Ok(true)
    }

    /// The complete body paragraph of a page that is eligible for original-paper capture.
    pub(crate) fn body_page_paper_source(document: &Document, page: u32) -> Result<Paragraph, DocumentError> {
        document.body_page_paper_source(page).map(app_paragraph).map_err(|_| DocumentError::Unsupported)
    }
}

impl RhwpWrap {
    /// The stored link of a named character style and the body and cell text that stores its shape.
    pub(crate) fn character_style_link(
        document: &Document, style: u8,
    ) -> Result<crate::CharacterStyleLink, DocumentError> {
        let link = document.character_style_link(style).map_err(edit_error)?;
        Ok(crate::CharacterStyleLink {
            shape: link.shape,
            definition: link.definition,
            ownership: match link.ownership {
                rhwp_wrap::CharacterStyleOwnership::Owned => crate::CharacterStyleOwnership::Owned,
                rhwp_wrap::CharacterStyleOwnership::SharedWithStyles(styles) =>
                    crate::CharacterStyleOwnership::SharedWithStyles(styles),
                rhwp_wrap::CharacterStyleOwnership::ReferencedByResources =>
                    crate::CharacterStyleOwnership::ReferencedByResources,
            },
            linked: link.linked.into_iter().map(|range| crate::CharacterStyleLinkedRange {
                anchor: app_paragraph(range.anchor),
                story: match range.story {
                    rhwp_wrap::CharacterStyleStory::Body => crate::CharacterStyleStory::Body,
                    rhwp_wrap::CharacterStyleStory::Header => crate::CharacterStyleStory::Header,
                    rhwp_wrap::CharacterStyleStory::Footer => crate::CharacterStyleStory::Footer,
                    rhwp_wrap::CharacterStyleStory::Footnote => crate::CharacterStyleStory::Footnote,
                    rhwp_wrap::CharacterStyleStory::Endnote => crate::CharacterStyleStory::Endnote,
                    rhwp_wrap::CharacterStyleStory::Memo => crate::CharacterStyleStory::Memo,
                    rhwp_wrap::CharacterStyleStory::TextBox => crate::CharacterStyleStory::TextBox,
                    rhwp_wrap::CharacterStyleStory::Caption => crate::CharacterStyleStory::Caption,
                    rhwp_wrap::CharacterStyleStory::MasterPage => crate::CharacterStyleStory::MasterPage,
                },
                in_table: range.in_table, bytes: range.bytes, text: range.text,
            }).collect(),
            other_references: link.other_references,
        })
    }

    /// Changes an owned character style definition and moves its linked text in the same engine edit.
    pub(crate) fn set_character_style_definition(
        document: &mut Document, style: u8, definition: [u8; 32], change: crate::CharacterStyleDefinitionChange,
    ) -> Result<crate::CharacterStyleDefinitionEdit, DocumentError> {
        let crate::CharacterStyleDefinitionChange { weight, slant, underline, strikethrough, size, text_color } = change;
        let change = rhwp_wrap::CharacterStyleDefinitionChange {
            weight: weight.map(|weight| match weight {
                FontWeight::Regular => rhwp_wrap::FontWeight::Regular,
                FontWeight::Bold => rhwp_wrap::FontWeight::Bold,
            }),
            slant: slant.map(|slant| match slant {
                FontSlant::Upright => rhwp_wrap::FontSlant::Upright,
                FontSlant::Italic => rhwp_wrap::FontSlant::Italic,
            }),
            underline, strikethrough, size, text_color,
        };
        let edit = document.set_character_style_definition(style, definition, change).map_err(edit_error)?;
        Ok(crate::CharacterStyleDefinitionEdit { changed: edit.changed, shape: edit.shape, ranges: edit.ranges })
    }
}

impl RhwpWrap {
    /// The single direct table and its stored SUM fields, read for a version comparison.
    pub(crate) fn comparison_source_sum_table(
        document: &Document, max_cells: usize,
    ) -> Option<crate::model::ComparisonSumTable<'_>> {
        use crate::model::{ComparisonStoredSum, ComparisonSumCell, ComparisonSumTable};

        let source = document.comparison_source_sum_table(max_cells)?;
        Some(ComparisonSumTable {
            address: app_table(source.address),
            dimensions: source.dimensions,
            cells: source.cells.into_iter().map(|cell| ComparisonSumCell {
                start: cell.start,
                paragraphs: cell.paragraphs,
                stored_sum: cell.stored_sum.map(|sum| ComparisonStoredSum {
                    field_id: sum.field_id, expression: sum.expression, precision: sum.precision, value: sum.value,
                }),
            }).collect(),
        })
    }
}

#[cfg(windows)]
impl RhwpWrap {
    /// A Jueony style package with the given paragraph style roots. A pair export keeps only
    /// a style and its next style. `saved_format` is the format of the bound file, if any.
    pub(crate) fn export_portable_paragraph_styles(
        document: &Document, roots: &[u8], pair_only: bool, saved_format: Option<crate::DocumentFormat>,
    ) -> Result<Vec<u8>, DocumentError> {
        document.export_portable_paragraph_styles_from_saved_format(roots, pair_only, saved_format.map(engine_format))
            .map_err(edit_error)
    }

    /// A Jueony style package for one paragraph or character style.
    pub(crate) fn export_portable_styles(
        document: &Document, style: u8, saved_format: Option<crate::DocumentFormat>,
    ) -> Result<Vec<u8>, DocumentError> {
        document.export_portable_styles_from_saved_format(style, saved_format.map(engine_format)).map_err(edit_error)
    }

    /// The outline numbering binding of one body paragraph as a portable file body.
    pub(crate) fn export_body_outline_binding(document: &Document, paragraph: Paragraph) -> Result<Vec<u8>, DocumentError> {
        document.export_body_outline_binding(body_paragraph(paragraph)).map_err(edit_error)
    }

    /// The outline level that a portable binding gives one body paragraph, checked against this document.
    pub(crate) fn checked_body_outline_binding_level(
        document: &Document, paragraph: Paragraph, bytes: &[u8],
    ) -> Result<u8, DocumentError> {
        document.checked_body_outline_binding_level(body_paragraph(paragraph), bytes).map_err(edit_error)
    }
}

// The proof is a contract value so the facade can return it without naming the adapter.
use crate::contracts::InlinePngPlacementProof;

impl RhwpWrap {
    /// Reopens `saved`, the encoded current document, and checks that its single page holds exactly the
    /// floating PNG the editor showed, with the same bytes, bounds and anchor paragraph `text`. It then
    /// places that PNG inline on the shadow copy, saves it in `format`, reopens it and checks that the page,
    /// the picture, its anchor and the paragraph match. `None` when any step differs.
    pub(crate) fn prove_inline_png_placement(
        saved: &[u8], format: DocumentFormat, owner: BodyObjectAddress,
        shown_png: &[u8], shown_bounds: [f64; 4], text: &str,
    ) -> Option<InlinePngPlacementProof> {
        use rhwp_wrap::{BodyPngPicture, PageRange};

        let address = picture_address(owner);
        let mut shadow = rhwp_wrap::open_document(saved).ok()?;
        let original_layout = shadow.layout(PageRange(0..1)).ok()?;
        let [saved_page] = original_layout.pages.as_slice() else { return None };
        let [pictured] = saved_page.pictures.as_slice() else { return None };
        let before = shadow.body_png_picture(address).ok()?;
        let anchor = shadow.body_picture_anchor(address).ok()?;
        let bounds = [pictured.bounds.x, pictured.bounds.y, pictured.bounds.width, pictured.bounds.height];
        if original_layout.total_pages != 1 || pictured.address != address || pictured.inline || before.inline
            || pictured.png != shown_png || before.png != shown_png || !text.is_char_boundary(anchor.byte)
            || bounds != shown_bounds || shadow.paragraph_text(address.anchor).ok() != Some(text)
        {
            #[cfg(test)]
            eprintln!("PNG placement {format:?}: floating image did not retain its exact owner, anchor or bounds after initial reopen");
            return None;
        }
        let proof = InlinePngPlacementProof { anchor_byte: anchor.byte, size: (before.width.0, before.height.0) };

        if !shadow.make_body_png_inline(address).ok()? { return None; }
        let staged = shadow.layout(PageRange(0..1)).ok()?;
        let wire = match format {
            DocumentFormat::Hwp => rhwp_wrap::DocumentFormat::Hwp,
            DocumentFormat::Hwpx => rhwp_wrap::DocumentFormat::Hwpx,
        };
        let output = shadow.encode(wire).ok()?;
        let reopened = rhwp_wrap::open_document(&output).ok()?;
        let expected = BodyPngPicture { inline: true, ..before };
        if staged.total_pages != 1 || reopened.layout(PageRange(0..1)).ok()? != staged
            || shadow.body_png_picture(address).ok()? != expected
            || reopened.body_png_picture(address).ok()? != expected
            || shadow.body_picture_anchor(address).ok()? != anchor
            || reopened.body_picture_anchor(address).ok()? != anchor
            || reopened.paragraph_text(address.anchor).ok() != Some(text)
        {
            #[cfg(test)]
            eprintln!("PNG placement {format:?}: inline image, anchor, or whole-page layout changed after same-format reopen");
            return None;
        }
        Some(proof)
    }
}

#[cfg(windows)]
fn engine_format(format: crate::DocumentFormat) -> rhwp_wrap::DocumentFormat {
    match format {
        crate::DocumentFormat::Hwp => rhwp_wrap::DocumentFormat::Hwp,
        crate::DocumentFormat::Hwpx => rhwp_wrap::DocumentFormat::Hwpx,
    }
}

/// Builds the wrapper's import package from a checked Jueony style package.
#[cfg(windows)]
pub(super) fn engine_portable_styles(styles: &crate::model::PortableStyles) -> rhwp_wrap::PortableStylePackage {
    use crate::model::{PortableStyleDefinition, PortableStyles};
    let definition = |style: &PortableStyleDefinition| rhwp_wrap::PortableParagraphStyleDefinition {
        name: style.name.clone(),
        english_name: style.english_name.clone(),
        paragraph: style.paragraph.clone(),
        character: style.character.clone(),
    };
    match styles {
        PortableStyles::Character(style) => rhwp_wrap::PortableStylePackage::Character(definition(style)),
        PortableStyles::Paragraphs(entries) => rhwp_wrap::PortableStylePackage::Paragraphs(
            entries.iter().map(|entry| rhwp_wrap::PortableParagraphStyleEntry {
                definition: definition(&entry.definition),
                next_package_index: entry.next_package_index,
            }).collect(),
        ),
    }
}

/// Converts the wrapper's story reading, keeping its record identities only as provenance.
#[cfg(windows)]
pub(super) fn story_evidence(
    owner: crate::story_evidence::StoryOwner, formats: rhwp_wrap::StoryFormatEvidence,
) -> Option<crate::story_evidence::StoryEvidence> {
    use crate::story_evidence::ParagraphRecordIdentity;
    let identity = |value: rhwp_wrap::ParagraphRecordIdentity| match value {
        rhwp_wrap::ParagraphRecordIdentity::Semantic => ParagraphRecordIdentity::Semantic,
        rhwp_wrap::ParagraphRecordIdentity::Instance(instance) => ParagraphRecordIdentity::Instance(instance),
    };
    let story = formats.generated_identities.into_iter().map(identity).collect();
    crate::story_evidence::StoryEvidence::new(owner, formats.host_text, formats.styles, story, identity(formats.host_identity))
}

impl RhwpWrap {
    /// Whether one body cell can be split into this many rows and columns.
    pub(crate) fn supports_body_cell_subdivision_dimensions(rows: u16, columns: u16) -> bool {
        rhwp_wrap::supports_body_cell_subdivision_dimensions(rows, columns)
    }

    /// 계산식's 형식 list in Hangul's order, as each is stored without its thousands comma.
    pub(crate) fn formula_formats() -> &'static [&'static str] {
        &rhwp_wrap::FORMULA_FORMATS
    }

    /// 메일 머지 필드 넣기's 주소록 필드 선택하기 list: each label and the command Hangul stores for it.
    pub(crate) fn mail_merge_address_fields() -> Vec<(&'static str, String)> {
        rhwp_wrap::MAIL_MERGE_ADDRESS_FIELDS.iter()
            .filter_map(|(label, _)| rhwp_wrap::mail_merge_address_command(label).map(|command| (*label, command)))
            .collect()
    }
}

#[cfg(windows)]
impl RhwpWrap {
    /// A detached HWPX review copy with one blank direct story in its second section.
    /// None when the saved source lies outside the scoped writer's input contract.
    pub(crate) fn encode_blank_story_review_copy(
        source: &[u8], kind: HeaderFooterKind,
    ) -> Result<Option<Vec<u8>>, DocumentError> {
        rhwp_wrap::encode_blank_story_review_copy(source, engine_story_kind(kind))
            .map_err(|_| DocumentError::EngineFailure)
    }

    /// N013: imports a checked package into a document created in memory. The
    /// wrapper proves it on an HWP and an HWPX copy and prints the reason of a refusal.
    pub(crate) fn import_portable_styles_before_first_save(
        document: &mut Document, styles: &crate::model::PortableStyles,
    ) -> Result<Vec<u8>, DocumentError> {
        document.import_portable_styles_before_first_save(&engine_portable_styles(styles)).map_err(edit_error)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn blank_template_reports_fonts_and_rejects_defaults_it_cannot_take() {
        let blank = BlankTemplate::new().unwrap();
        let template = blank.body_font_ids().unwrap();
        for (language, id) in template.into_iter().enumerate() {
            let declared = blank.font_declarations(language).unwrap();
            assert!(declared.iter().any(|(candidate, _)| *candidate == id), "language {language}");
        }
        assert!(blank.font_declarations(7).is_err());

        let same = BlankTemplate::with_defaults(None, Some(template)).unwrap();
        assert_eq!(same.body_font_ids().unwrap(), template);
        assert!(matches!(BlankTemplate::with_defaults(None, Some([u16::MAX; 7])), Err(DocumentError::InvalidRange)));
        let document = BlankTemplate::with_defaults(None, None).unwrap().into_document();
        assert_eq!(document.paragraph_text(BodyParagraph { section: 0, paragraph: 0 }).unwrap(), "");
    }

    /// R04: the narrower translations of PNG page transfers and section boundaries keep a missing
    /// target and unsupported content apart from every other wrapper failure.
    #[test]
    fn page_transfer_and_section_boundary_errors_translate_to_jueony_errors() {
        use EditDocumentError::*;
        for (error, png, boundary) in [
            (ParagraphNotFound, DocumentError::EngineFailure, DocumentError::InvalidRange),
            (InvalidRange, DocumentError::InvalidRange, DocumentError::InvalidRange),
            (InvalidTableSize, DocumentError::EngineFailure, DocumentError::EngineFailure),
            (UnsupportedContent, DocumentError::Unsupported, DocumentError::Unsupported),
            (EditFailed, DocumentError::EngineFailure, DocumentError::EngineFailure),
            (RecoveryFailed, DocumentError::EngineFailure, DocumentError::EngineFailure),
        ] {
            assert_eq!(png_page_error(error), png, "{error:?}");
            assert_eq!(section_boundary_error(error), boundary, "{error:?}");
        }
    }
}
