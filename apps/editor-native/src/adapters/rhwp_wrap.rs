use crate::memo_editing::{BodyMemo, BodyMemoAddress};
use crate::field_editing::{BodyField, BodyFieldAddress};
use crate::bookmark_editing::{BodyBookmark, BodyBookmarkAddress};
use crate::model::{ParagraphTabStop, ParagraphTabs};
use crate::contracts::{DocumentEngine, DocumentError, DocumentFormat};
use crate::model::{
    BodyObjectAddress, BodyObjectStory, ReplaceBodyObjectText,
    BodyCaretRect, BodyCharacterFormat, BodyUnderline, CellParagraph, CellTextPosition, CellTextRange, CharacterFormat,
    DocumentPage, DocumentSourceLocation, HeaderFooterAddress, HeaderFooterKind, HeaderFooterPages, HeaderFooterTemplate,
    FontSlant, FontWeight, PageCaretRect, PageLayout, PageLength, PageMargins, PageOrientation, PagePicture, PageRect,
    PageTextRun, Paragraph, ParagraphAlignment, ParagraphBreaking, ParagraphGeometry, ParagraphOptions, ParagraphNumbering, SectionPageSetup, TableAddress, TableCellRegion,
    TableColumnSide, TableDimensions, TextPosition, TextRange,
};
use rhwp_wrap::{
    BodyParagraph, Document, DocumentCheckpoint, DocumentEdit, EditDocumentError, EncodeDocumentError, NewDocument, OpenDocumentError,
    LayoutDocumentError, PageRange, ReadDocumentError,
};
use std::ops::Range;
pub use rhwp_wrap::{InkCommand, InkPaint, InkSegment, InkStroke};
pub use rhwp_wrap::{DrawnContent, TextArtLook, chart_spec};

#[path = "page_drawings.rs"]
mod page_drawings;
#[cfg(windows)]
#[path = "text_direction.rs"]
mod text_direction;
#[path = "annotations.rs"]
mod annotation_calls;
#[path = "cell_view.rs"]
mod cell_view;
#[path = "table_ops.rs"]
mod table_ops;
#[cfg(windows)]
pub use cell_view::DocumentCellViewResolver;
#[cfg(windows)]
#[path = "hwpx_rectangle_package.rs"]
mod hwpx_rectangle_package;
#[cfg(windows)]
#[path = "protected_format.rs"]
pub(crate) mod protected_format;
#[path = "clip_calls.rs"]
mod clip_calls;
#[path = "cell_looks.rs"]
pub(crate) mod cell_looks;
#[path = "engine_calls.rs"]
pub(crate) mod engine_calls;
// N012: character styles created or imported on a record of their own.
#[path = "character_style_calls.rs"]
mod character_style_calls;
#[path = "story_screen_calls.rs"]
mod story_screen_calls;
#[path = "form_projection.rs"]
pub(crate) mod form_projection;
#[path = "document_reading.rs"]
mod document_reading;
#[path = "recipe_engine_calls.rs"]
mod recipe_engine_calls;
#[path = "text_format_calls.rs"]
mod text_format_calls;
#[path = "picture_edits.rs"]
mod picture_edits;
#[path = "engine_queries.rs"]
mod engine_queries;
#[path = "engine_security.rs"]
mod engine_security;
// 변경 내용 추적, 문서 비교 and versions kept in the document.
#[path = "tracking_calls.rs"]
mod tracking;
#[path = "story_edits.rs"]
pub mod story_edits;

pub(crate) struct RhwpWrap;

#[cfg(windows)]
#[derive(PartialEq)]
pub(crate) struct BoundHwpSumCopy(rhwp_wrap::VerifiedHwpSumCopy);

#[cfg(windows)]
impl BoundHwpSumCopy {
    pub(crate) const MAX_SOURCE_BYTES: u64 = rhwp_wrap::VerifiedHwpSumCopy::MAX_SOURCE_BYTES as u64;

    pub(crate) fn stored(&self) -> &str { self.0.stored() }
    pub(crate) fn calculated(&self) -> &str { self.0.calculated() }
    pub(crate) fn bytes(&self) -> &[u8] { self.0.bytes() }
}

#[cfg(windows)]
pub(crate) struct BoundHwpxRectangleCut(rhwp_wrap::PreparedHwpxRectangleCut);

#[cfg(windows)]
pub(crate) struct BoundHwpxTableCut(rhwp_wrap::PreparedHwpxTableCut);

#[cfg(windows)]
impl BoundHwpxTableCut {
    pub(crate) fn fragment(&self) -> PlainTableFragment { PlainTableFragment(self.0.fragment().clone()) }
}

#[cfg(windows)]
impl BoundHwpxRectangleCut {
    pub(crate) fn fragment(&self) -> PlainRectangleFragment {
        PlainRectangleFragment(self.0.fragment().clone())
    }
}

/// Engine-owned evidence for one explicitly approved stored SUM refresh.
pub(crate) struct StoredSumPlan(rhwp_wrap::StoredSumRefresh);

impl std::fmt::Debug for StoredSumPlan {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.debug_struct("StoredSumPlan").finish_non_exhaustive()
    }
}

impl StoredSumPlan {
    pub(crate) fn field_id(&self) -> u32 { self.0.field_id }
    pub(crate) fn expression(&self) -> &str { &self.0.expression }
    pub(crate) fn stored(&self) -> &str { &self.0.stored }
    pub(crate) fn calculated(&self) -> &str { &self.0.calculated }
}

impl RhwpWrap {
    #[cfg(windows)]
    pub(crate) fn prepare_bound_hwpx_table_cut(document: &Document, original_zip: &[u8], table: TableAddress)
        -> Result<BoundHwpxTableCut, DocumentError>
    {
        let rejected = |stage: &str| {
            #[cfg(feature = "native-isolated-desktop-tests")]
            eprintln!("G114 HWPX table cut rejected at {stage}");
            let _ = stage;
            DocumentError::Unsupported
        };
        let original = hwpx_rectangle_package::RectanglePackage::read(original_zip).map_err(|_| rejected("original ZIP"))?;
        let ids = original.table_cut_ids().map_err(|_| rejected("raw table owner and IDs"))?;
        let cut = document.prepare_bound_hwpx_table_cut(original_zip, engine_table(table), &ids)
            .map_err(|error| rejected(&format!("staged model ({error:?})")))?;
        let saved = cut.encode().map_err(|_| rejected("staged encode"))?;
        let saved = hwpx_rectangle_package::RectanglePackage::read(&saved).map_err(|_| rejected("saved ZIP"))?;
        original.verify_table_removal(&saved).map_err(|_| rejected("non-target ZIP or surviving paragraph IDs"))?;
        Ok(BoundHwpxTableCut(cut))
    }

    #[cfg(windows)]
    pub(crate) fn commit_bound_hwpx_table_cut(document: &mut Document, cut: BoundHwpxTableCut, published: &PlainTableFragment)
        -> Result<TextPosition, DocumentError>
    {
        document.commit_bound_hwpx_table_cut(cut.0, &published.0).map(app_position).map_err(edit_error)
    }

    pub(crate) fn flat_table_form(document: &Document) -> Result<form_projection::TableFormProjection, DocumentError> {
        document.flat_table_form().map(form_projection::TableFormProjection).map_err(edit_error)
    }

    #[cfg(windows)]
    pub(crate) const HWPX_RECTANGLE_ZIP_LIMIT: u64 = hwpx_rectangle_package::ZIP_LIMIT;

    #[cfg(windows)]
    pub(crate) fn prepare_bound_hwpx_rectangle_cut(
        document: &Document, original_zip: &[u8], owner: BodyObjectAddress,
    ) -> Result<BoundHwpxRectangleCut, DocumentError> {
        use hwpx_rectangle_package::RectanglePackage;
        let rejected = |stage: &str| {
            #[cfg(feature = "native-isolated-desktop-tests")]
            eprintln!("G114 HWPX rectangle cut rejected at {stage}");
            let _ = stage;
            DocumentError::Unsupported
        };
        let original = RectanglePackage::read(original_zip).map_err(|_| rejected("original ZIP"))?;
        let caret = original.saved_caret().map_err(|_| rejected("raw saved caret"))?;
        let staged = document.prepare_bound_hwpx_rectangle_cut(original_zip, engine_body_object(owner), caret)
            .map_err(|reason| rejected(&format!("model validation ({reason:?})")))?;
        let saved = staged.encode().map_err(|_| rejected("staged encode"))?;
        let saved = RectanglePackage::read(&saved).map_err(|_| rejected("saved ZIP"))?;
        original.verify_removal(&saved).map_err(|_| rejected("raw package comparison"))?;
        Ok(BoundHwpxRectangleCut(staged))
    }

    #[cfg(windows)]
    pub(crate) fn commit_bound_hwpx_rectangle_cut(
        document: &mut Document, cut: BoundHwpxRectangleCut, published: &crate::PlainRectangleFragment,
    ) -> Result<TextPosition, DocumentError> {
        document.commit_bound_hwpx_rectangle_cut(cut.0, &published.0).map(app_position).map_err(edit_error)
    }

    pub(crate) fn stored_formula_parts(
        document: &Document, source: CellParagraph,
    ) -> Option<(&str, &str, &str)> {
        document.stored_formula_parts(engine_cell(source))
    }

    pub(crate) fn stored_table_formula(document: &Document, source: CellParagraph) -> Option<&str> {
        document.stored_table_formula(engine_cell(source))
    }

    pub(crate) fn preview_stored_sum_refresh(
        document: &Document, source: CellParagraph, include_average: bool,
    ) -> Result<StoredSumPlan, DocumentError> {
        let source = engine_cell(source);
        let plan = if include_average { document.preview_stored_direct_formula_refresh(source) }
            else { document.preview_stored_sum_refresh(source) };
        plan.map(StoredSumPlan).ok_or(DocumentError::Unsupported)
    }

    pub(crate) fn apply_stored_sum_refresh(
        &self, document: &mut Document, source: CellParagraph, approved: &StoredSumPlan,
    ) -> Result<bool, DocumentError> {
        document
            .apply_stored_sum_refresh(engine_cell(source), &approved.0)
            .map_err(|error| match error {
                EditDocumentError::UnsupportedContent => DocumentError::Unsupported,
                EditDocumentError::InvalidRange => DocumentError::StaleVersion,
                _ => DocumentError::EngineFailure,
            })
    }

    pub(crate) fn preview_stored_formula_edit(
        document: &Document, source: CellParagraph, expression: &str, format: &str,
    ) -> Result<StoredSumPlan, DocumentError> {
        document.preview_stored_direct_formula_edit(engine_cell(source), expression, format)
            .map(StoredSumPlan).ok_or(DocumentError::Unsupported)
    }
}

/// A bounded, same-format editable table fragment.
#[derive(Clone, PartialEq, Eq)]
pub struct PlainTableFragment(rhwp_wrap::PlainTableFragment);

impl std::fmt::Debug for PlainTableFragment {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.debug_struct("PlainTableFragment").finish_non_exhaustive()
    }
}

impl PlainTableFragment {
    pub const MAX_WIRE_BYTES: usize = rhwp_wrap::PlainTableFragment::MAX_WIRE_BYTES;

    /// Encode the bounded clipboard packet.
    pub fn encode_clipboard(&self) -> Result<Vec<u8>, DocumentError> {
        self.0.encode_clipboard().map_err(edit_error)
    }

    /// Read a clipboard candidate. Insertion still verifies the sealed fragment.
    pub fn decode_clipboard(bytes: &[u8]) -> Result<Self, DocumentError> {
        rhwp_wrap::PlainTableFragment::decode_clipboard(bytes).map(Self).map_err(edit_error)
    }
}

/// 개체 속성 is plain numbers, the same in the wrapper and the app.
pub use rhwp_wrap::{
    ObjectAlignment, ObjectEquation, ObjectFill, ObjectGradient, ObjectKind, ObjectLine, ObjectLook, ObjectPicture, ObjectShadow,
    ObjectTextBox, PictureGlowLook, PictureReflectionLook, PictureShadowLook,
};

/// An opaque, validated clipboard fragment for a plain body rectangle.
#[derive(Clone, Debug, PartialEq)]
pub struct PlainRectangleFragment(rhwp_wrap::PlainRectangleFragment);

impl PlainRectangleFragment {
    pub const MAX_WIRE_BYTES: usize = rhwp_wrap::PlainRectangleFragment::MAX_WIRE_BYTES;

    pub fn encode_clipboard(&self) -> Result<Vec<u8>, DocumentError> {
        self.0.encode_clipboard().map_err(edit_error)
    }

    pub fn decode_clipboard(bytes: &[u8]) -> Result<Self, DocumentError> {
        rhwp_wrap::PlainRectangleFragment::decode_clipboard(bytes).map(Self).map_err(edit_error)
    }
}

#[derive(Debug)]
pub(crate) struct PageHideTarget(rhwp_wrap::PageHideTarget);

#[derive(Debug)]
pub(crate) struct BodyPageRemovalTarget(rhwp_wrap::BodyPageRemoval);

impl BodyPageRemovalTarget {
    pub(crate) fn page(&self) -> u32 { self.0.page() }
    pub(crate) fn paragraph(&self) -> Paragraph { app_paragraph(self.0.paragraph()) }
    pub(crate) fn text(&self) -> &str { self.0.text() }
}

impl PageHideTarget {
    pub(crate) fn flags(&self) -> crate::PageHideFlags {
        let rhwp_wrap::PageHideFlags { header, footer, master_page, border, fill, page_number } = self.0.flags();
        crate::PageHideFlags { header, footer, master_page, border, fill, page_number }
    }

    pub(crate) fn paragraph(&self) -> Paragraph {
        app_paragraph(self.0.paragraph())
    }
}

#[cfg(windows)]
impl RhwpWrap {
    pub(crate) fn prepare_bound_hwp_sum_copy(
        document: &Document, source: &[u8], target: CellParagraph,
    ) -> Result<BoundHwpSumCopy, DocumentError> {
        document.prepare_bound_hwp_sum_copy(source, engine_cell(target))
            .map(BoundHwpSumCopy)
            .map_err(|_| DocumentError::Unsupported)
    }

    pub(crate) fn group_text_hit(document: &Document, page: u32, x: f64, y: f64) -> Option<crate::GroupTextHit> {
        let owner = |group: rhwp_wrap::BodyObjectAddress| crate::BodyObjectAddress {
            anchor: app_paragraph(group.anchor), control: group.control,
        };
        Some(match document.group_text_hit(page, x, y)? {
            rhwp_wrap::GroupTextHit::Direct(hit) => crate::GroupTextHit::Direct(crate::DirectGroupTextHit {
                group: owner(hit.group), child: hit.child, utf16: hit.utf16, bounds: page_rect(hit.bounds),
                root_bounds: hit.root_bounds.map(page_rect),
            }),
            rhwp_wrap::GroupTextHit::Nested(hit) => crate::GroupTextHit::Nested(crate::NestedGroupTextHit {
                group: owner(hit.group), children: hit.children, utf16: hit.utf16, bounds: page_rect(hit.bounds),
            }),
        })
    }

    pub(crate) fn nested_group_text_hit(
        document: &Document, page: u32, x: f64, y: f64,
    ) -> Option<crate::NestedGroupTextHit> {
        let hit = document.nested_group_text_hit(page, x, y)?;
        Some(crate::NestedGroupTextHit {
            group: crate::BodyObjectAddress { anchor: app_paragraph(hit.group.anchor), control: hit.group.control },
            children: hit.children, utf16: hit.utf16, bounds: page_rect(hit.bounds),
        })
    }

    pub(crate) fn direct_group_text_hit(
        document: &Document, page: u32, x: f64, y: f64,
    ) -> Option<crate::DirectGroupTextHit> {
        document.direct_group_text_hit(page, x, y).map(Self::app_direct_group_text_hit)
    }

    pub(crate) fn direct_group_shape_hit(
        document: &Document, page: u32, x: f64, y: f64,
    ) -> Option<crate::DirectGroupShapeHit> {
        document.direct_group_shape_hit(page, x, y).map(|hit| crate::DirectGroupShapeHit {
            group: crate::BodyObjectAddress { anchor: app_paragraph(hit.group.anchor), control: hit.group.control },
            child: hit.child, bounds: page_rect(hit.bounds),
        })
    }

    pub(crate) fn direct_group_text_view(
        document: &Document, page: u32, x: f64, y: f64,
    ) -> Option<(crate::DirectGroupTextHit, String)> {
        document.direct_group_text_view(page, x, y).map(|(hit, text)| (Self::app_direct_group_text_hit(hit), text))
    }

    pub(crate) fn deep_group_text_view(
        document: &Document, page: u32, x: f64, y: f64,
    ) -> Option<(crate::DeepGroupTextHit, String)> {
        let (hit, text) = document.deep_group_text_view(page, x, y)?;
        Some((crate::DeepGroupTextHit {
            group: crate::BodyObjectAddress { anchor: app_paragraph(hit.group.anchor), control: hit.group.control },
            path: hit.path, utf16: hit.utf16, bounds: page_rect(hit.bounds),
        }, text))
    }

    pub(crate) fn nested_group_text_view(
        document: &Document, page: u32, x: f64, y: f64,
    ) -> Option<(crate::NestedGroupTextHit, String)> {
        let (hit, text) = document.nested_group_text_view(page, x, y)?;
        Some((crate::NestedGroupTextHit {
            group: crate::BodyObjectAddress { anchor: app_paragraph(hit.group.anchor), control: hit.group.control },
            children: hit.children, utf16: hit.utf16, bounds: page_rect(hit.bounds),
        }, text))
    }

    #[cfg(windows)]
    pub(crate) fn replace_inline_equation_script(
        document: &mut Document, format: DocumentFormat, page: u32, owner: BodyObjectAddress,
original: &str, script: Option<&str>,
    ) -> Result<bool, DocumentError> {
        let format = match format {
            DocumentFormat::Hwp => rhwp_wrap::DocumentFormat::Hwp,
            DocumentFormat::Hwpx => rhwp_wrap::DocumentFormat::Hwpx,
        };
        let owner = engine_body_object(owner);
        match script {
            Some(script) => document.replace_inline_equation_script(format, page, owner, original, script),
            None => document.delete_inline_equation(format, page, owner, original).map(|()| true),
        }.map_err(edit_error)
    }

    #[cfg(windows)]
    pub(crate) fn replace_group_text_line(
        document: &mut Document, format: DocumentFormat, point: (f64, f64),
        hit: &crate::DirectGroupTextHit, original: &str, replacement: &str,
    ) -> Result<bool, DocumentError> {
        let (engine_hit, current) = document.direct_group_text_view(0, point.0, point.1)
            .ok_or(DocumentError::StaleVersion)?;
        if current != original || Self::app_direct_group_text_hit(engine_hit.clone()) != *hit {
            return Err(DocumentError::StaleVersion);
        }
        let format = match format {
            DocumentFormat::Hwp => rhwp_wrap::DocumentFormat::Hwp,
            DocumentFormat::Hwpx => rhwp_wrap::DocumentFormat::Hwpx,
        };
        document.replace_direct_group_text_line(format, point, &engine_hit, original, replacement)
            .map_err(edit_error)
    }

    #[cfg(windows)]
    pub(crate) fn replace_nested_group_text_line(
        document: &mut Document, format: DocumentFormat, point: (f64, f64),
        hit: &crate::NestedGroupTextHit, original: &str, replacement: &str,
    ) -> Result<bool, DocumentError> {
        let (engine_hit, current) = document.nested_group_text_view(0, point.0, point.1)
            .ok_or(DocumentError::StaleVersion)?;
        let app_hit = crate::NestedGroupTextHit {
            group: crate::BodyObjectAddress { anchor: app_paragraph(engine_hit.group.anchor), control: engine_hit.group.control },
            children: engine_hit.children, utf16: engine_hit.utf16.clone(), bounds: page_rect(engine_hit.bounds),
        };
        if current != original || app_hit != *hit {
            return Err(DocumentError::StaleVersion);
        }
        let format = match format {
            DocumentFormat::Hwp => rhwp_wrap::DocumentFormat::Hwp,
            DocumentFormat::Hwpx => rhwp_wrap::DocumentFormat::Hwpx,
        };
        document.replace_nested_group_text_line(format, point, &engine_hit, original, replacement)
            .map_err(edit_error)
    }

    #[cfg(windows)]
    pub(crate) fn replace_deep_group_text_line(
        document: &mut Document, format: DocumentFormat, point: (f64, f64),
        hit: &crate::DeepGroupTextHit, original: &str, replacement: &str,
    ) -> Result<bool, DocumentError> {
        let (engine_hit, current) = document.deep_group_text_view(0, point.0, point.1)
            .ok_or(DocumentError::StaleVersion)?;
        let app_hit = crate::DeepGroupTextHit {
            group: crate::BodyObjectAddress { anchor: app_paragraph(engine_hit.group.anchor), control: engine_hit.group.control },
            path: engine_hit.path.clone(), utf16: engine_hit.utf16.clone(), bounds: page_rect(engine_hit.bounds),
        };
        if current != original || app_hit != *hit {
            return Err(DocumentError::StaleVersion);
        }
        let format = match format {
            DocumentFormat::Hwp => rhwp_wrap::DocumentFormat::Hwp,
            DocumentFormat::Hwpx => rhwp_wrap::DocumentFormat::Hwpx,
        };
        document.replace_deep_group_text_line(format, point, &engine_hit, original, replacement)
            .map_err(edit_error)
    }

    fn app_direct_group_text_hit(hit: rhwp_wrap::DirectGroupTextHit) -> crate::DirectGroupTextHit {
        crate::DirectGroupTextHit {
            root_bounds: hit.root_bounds.map(page_rect),
            group: crate::BodyObjectAddress { anchor: app_paragraph(hit.group.anchor), control: hit.group.control },
            child: hit.child,
            utf16: hit.utf16,
            bounds: page_rect(hit.bounds),
        }
    }

    pub(crate) fn is_nested_caption_end_change(source: &str, replacement: &str) -> bool {
        rhwp_wrap::is_nested_caption_end_change(source, replacement)
    }

    pub(crate) fn is_nested_hangul_caption_end_change(source: &str, replacement: &str) -> bool {
        rhwp_wrap::is_nested_hangul_caption_end_change(source, replacement)
    }

    pub(crate) fn is_manual_nested_hangul_caption_end_change(source: &str, replacement: &str) -> bool {
        rhwp_wrap::is_manual_nested_hangul_caption_end_change(source, replacement)
    }

    pub(crate) fn supports_nested_hangul_caption_text(text: &str) -> bool {
        rhwp_wrap::supports_nested_hangul_caption_text(text)
    }

    pub(crate) fn inline_png_view_stamp(
        document: &Document, owner: BodyObjectAddress,
    ) -> Option<(crate::view_preferences::DocumentContentFingerprint, PageLength, PageLength)> {
        let picture = document.body_png_picture(picture_address(owner)).ok()?;
        if !picture.inline {
            return None;
        }
        Some((
            crate::view_preferences::DocumentContentFingerprint::of(&picture.png),
            PageLength(picture.width.0),
            PageLength(picture.height.0),
        ))
    }

    pub(crate) fn paragraph_style_details(
        document: &Document, id: u8,
    ) -> Result<crate::ParagraphStyleDetails, DocumentError> {
        let details = document.paragraph_style_details(id).map_err(|_| DocumentError::Unsupported)?;
        Ok(crate::ParagraphStyleDetails {
            margin_left: details.margin_left,
            margin_right: details.margin_right,
            indent: details.indent,
            alignment: details.alignment,
            line_spacing: details.line_spacing,
            line_spacing_percent: details.line_spacing_percent,
            font: details.font,
            font_size: details.font_size,
            ratio: details.ratio,
            spacing: details.spacing,
            next: details.next,
            heading: details.heading,
        })
    }

    pub(crate) fn stored_paragraph_style_basics(
        document: &Document, id: u8,
    ) -> Result<crate::ParagraphStyleBasics, DocumentError> {
        let rhwp_wrap::ParagraphStyleBasics { id, name, font_size, bold, italic, alignment } =
            document.paragraph_style_basics(id).map_err(|_| DocumentError::Unsupported)?;
        Ok(crate::ParagraphStyleBasics { id, name, font_size, bold, italic, alignment })
    }

    pub(crate) fn paragraph_style_shape_ids(document: &Document, style: u8) -> Result<(u16, u16), DocumentError> {
        document.paragraph_style_shape_ids(style).map_err(|error| match error {
            EditDocumentError::InvalidRange => DocumentError::InvalidRange,
            _ => DocumentError::Unsupported,
        })
    }

    pub(crate) fn paragraph_style_owners(document: &Document, id: u8) -> Result<crate::ParagraphStyleOwners, DocumentError> {
        let owners = document.paragraph_style_owners(id).map_err(|error| match error {
            EditDocumentError::InvalidRange => DocumentError::InvalidRange,
            _ => DocumentError::Unsupported,
        })?;
        Ok(crate::ParagraphStyleOwners {
            body: owners.body.into_iter().map(app_paragraph).collect(),
            next_style_sources: owners.next_style_sources,
        })
    }

    pub(crate) fn match_paragraph_style_basics(
        document: &Document, expected: &crate::ParagraphStyleBasics, fonts: [&str; 7],
    ) -> Result<(), DocumentError> {
        let crate::ParagraphStyleBasics { id, name, font_size, bold, italic, alignment } = expected.clone();
        let expected = rhwp_wrap::ParagraphStyleBasics { id, name, font_size, bold, italic, alignment };
        document.match_paragraph_style_basics(&expected, fonts).map_err(|_| DocumentError::Unsupported)
    }
}

#[cfg(windows)]
#[derive(Debug, PartialEq)]
pub(crate) struct FinalTwoLineEvidence(rhwp_wrap::FinalTwoLinePasteEvidence);

#[cfg(windows)]
impl FinalTwoLineEvidence {
    pub(crate) fn review_copy(bytes: &[u8], format: DocumentFormat, at: TextPosition, lines: [&str; 2])
        -> Result<Self, DocumentError>
    {
        let mut copy = rhwp_wrap::open_document(bytes).map_err(|_| DocumentError::InvalidDocument)?;
        let caret = engine_position(at);
        let evidence = Self(copy.review_final_two_line_paste(caret, lines).map_err(|_| DocumentError::Unsupported)?);
        copy.paste_body(caret, caret, &lines).map_err(|_| DocumentError::EngineFailure)?;
        let format = match format {
            DocumentFormat::Hwp => rhwp_wrap::DocumentFormat::Hwp,
            DocumentFormat::Hwpx => rhwp_wrap::DocumentFormat::Hwpx,
        };
        let encoded = copy.encode(format).map_err(|_| DocumentError::ContentLoss)?;
        let reopened = rhwp_wrap::open_document(&encoded).map_err(|_| DocumentError::InvalidDocument)?;
        evidence.verify(&reopened)?;
        Ok(evidence)
    }

    pub(crate) fn source_style(&self) -> (&str, &str, &str, Option<bool>) {
        self.0.source_style()
    }

    pub(crate) fn resolved_format(&self) -> [u8; 32] {
        self.0.resolved_format()
    }

    pub(crate) fn verify(&self, document: &Document) -> Result<(), DocumentError> {
        document.verify_final_two_line_paste(&self.0).map_err(|_| DocumentError::EngineFailure)
    }
}

fn body_paragraph(paragraph: Paragraph) -> BodyParagraph {
    BodyParagraph {
        section: paragraph.section,
        paragraph: paragraph.index,
    }
}

fn app_paragraph(paragraph: BodyParagraph) -> Paragraph {
    Paragraph { section: paragraph.section, index: paragraph.paragraph }
}

/// 금칙 문자 사용자 설정 for layout on this thread (see [`crate::set_line_break_forbidden`]).
/// See [`crate::readable_bullet_char`].
pub(crate) fn readable_bullet_char(mark: char) -> char {
    rhwp_wrap::readable_bullet_char(mark)
}

pub(crate) fn set_line_break_forbidden(lists: Option<(&str, &str)>) {
    rhwp_wrap::Document::set_line_break_forbidden(lists);
}

pub(crate) fn app_search_fragment(fragment: rhwp_wrap::CellSearchFragment) -> crate::CellSearchFragment {
    crate::CellSearchFragment {
        page_index: fragment.page_index, run: fragment.run, utf16: fragment.utf16,
        bounds: crate::PageRect {
            x: fragment.bounds.x, y: fragment.bounds.y, width: fragment.bounds.width, height: fragment.bounds.height,
        },
    }
}

fn engine_vertical_caption(direction: crate::NestedVerticalCaption) -> rhwp_wrap::NestedVerticalCaption {
    match direction {
        crate::NestedVerticalCaption::Top => rhwp_wrap::NestedVerticalCaption::Top,
        crate::NestedVerticalCaption::Bottom => rhwp_wrap::NestedVerticalCaption::Bottom,
    }
}

fn engine_caption_direction(direction: crate::NestedCaptionDirection) -> rhwp_wrap::NestedCaptionDirection {
    match direction {
        crate::NestedCaptionDirection::Vertical(vertical) =>
            rhwp_wrap::NestedCaptionDirection::Vertical(engine_vertical_caption(vertical)),
        crate::NestedCaptionDirection::Left => rhwp_wrap::NestedCaptionDirection::Left,
        crate::NestedCaptionDirection::Right => rhwp_wrap::NestedCaptionDirection::Right,
    }
}

fn engine_nested_fill(fill: crate::model::NestedTableFill) -> rhwp_wrap::NestedTableFill {
    match fill {
        crate::model::NestedTableFill::Dates(step) => rhwp_wrap::NestedTableFill::Dates(engine_table_date_step(step)),
        crate::model::NestedTableFill::Integers => rhwp_wrap::NestedTableFill::Integers,
        crate::model::NestedTableFill::Copies => rhwp_wrap::NestedTableFill::Copies,
    }
}

fn engine_nested_cell(address: &crate::NestedCellAddress) -> rhwp_wrap::NestedCellAddress {
    let path = address.path.iter().map(|step| rhwp_wrap::CellPathStep {
        control: step.control, row: step.row, column: step.column, paragraph: step.paragraph,
    }).collect();
    rhwp_wrap::NestedCellAddress { anchor: body_paragraph(address.anchor), path }
}

fn app_paragraph_alignment(alignment: rhwp_wrap::ParagraphAlignment) -> ParagraphAlignment {
    use rhwp_wrap::ParagraphAlignment as Engine;
    match alignment {
        Engine::Justify => ParagraphAlignment::Justify,
        Engine::Left => ParagraphAlignment::Left,
        Engine::Right => ParagraphAlignment::Right,
        Engine::Center => ParagraphAlignment::Center,
        Engine::Distribute => ParagraphAlignment::Distribute,
        Engine::Split => ParagraphAlignment::Split,
    }
}

fn engine_paragraph_alignment(alignment: ParagraphAlignment) -> rhwp_wrap::ParagraphAlignment {
    use rhwp_wrap::ParagraphAlignment as Engine;
    match alignment {
        ParagraphAlignment::Justify => Engine::Justify,
        ParagraphAlignment::Left => Engine::Left,
        ParagraphAlignment::Right => Engine::Right,
        ParagraphAlignment::Center => Engine::Center,
        ParagraphAlignment::Distribute => Engine::Distribute,
        ParagraphAlignment::Split => Engine::Split,
    }
}

pub(crate) fn footer_address(address: rhwp_wrap::HeaderFooterAddress) -> HeaderFooterAddress {
    HeaderFooterAddress {
        anchor: app_paragraph(address.anchor), control: address.control,
        kind: match address.kind {
            rhwp_wrap::HeaderFooterKind::Header => HeaderFooterKind::Header,
            rhwp_wrap::HeaderFooterKind::Footer => HeaderFooterKind::Footer,
        },
        pages: match address.pages {
            rhwp_wrap::HeaderFooterPages::All => HeaderFooterPages::All,
            rhwp_wrap::HeaderFooterPages::Even => HeaderFooterPages::Even,
            rhwp_wrap::HeaderFooterPages::Odd => HeaderFooterPages::Odd,
        },
    }
}

fn engine_footer(address: HeaderFooterAddress) -> rhwp_wrap::HeaderFooterAddress {
    rhwp_wrap::HeaderFooterAddress {
        anchor: body_paragraph(address.anchor), control: address.control,
        kind: engine_story_kind(address.kind), pages: engine_story_pages(address.pages),
    }
}

fn engine_story_kind(kind: HeaderFooterKind) -> rhwp_wrap::HeaderFooterKind {
    match kind {
        HeaderFooterKind::Header => rhwp_wrap::HeaderFooterKind::Header,
        HeaderFooterKind::Footer => rhwp_wrap::HeaderFooterKind::Footer,
    }
}

fn engine_story_pages(pages: HeaderFooterPages) -> rhwp_wrap::HeaderFooterPages {
    match pages {
        HeaderFooterPages::All => rhwp_wrap::HeaderFooterPages::All,
        HeaderFooterPages::Even => rhwp_wrap::HeaderFooterPages::Even,
        HeaderFooterPages::Odd => rhwp_wrap::HeaderFooterPages::Odd,
    }
}

use crate::note_editing::{BodyNoteAddress, BodyNoteKind};

fn note_error(error: rhwp_wrap::BodyNoteError) -> DocumentError {
    use rhwp_wrap::BodyNoteError::*;
    match error {
        BodyNotFound | NoteNotFound | InvalidRange => DocumentError::InvalidRange,
        UnsupportedContent => DocumentError::Unsupported,
        UpdateFailed | RecoveryFailed => DocumentError::EngineFailure,
    }
}

fn engine_note(address: BodyNoteAddress) -> rhwp_wrap::BodyNoteAddress {
    rhwp_wrap::BodyNoteAddress {
        anchor: body_paragraph(address.anchor),
        control: address.control,
        paragraph: address.paragraph,
        kind: engine_note_kind(address.kind),
    }
}

fn engine_story_paragraph(paragraph: crate::StoryParagraph) -> rhwp_wrap::StoryParagraph {
    use crate::StoryParagraph as App;
    match paragraph {
        App::Cell(cell) => rhwp_wrap::StoryParagraph::Cell(engine_cell(cell)),
        App::TextBox { owner, paragraph } => rhwp_wrap::StoryParagraph::TextBox { owner: engine_body_object(owner), paragraph },
        App::HeaderFooter { owner, paragraph } => rhwp_wrap::StoryParagraph::HeaderFooter { owner: engine_footer(owner), paragraph },
        App::Note(note) => rhwp_wrap::StoryParagraph::Note(engine_note(note)),
    }
}

fn engine_number_text(what: crate::PageNumberText) -> rhwp_wrap::PageNumberText {
    match what {
        crate::PageNumberText::Current => rhwp_wrap::PageNumberText::Current,
        crate::PageNumberText::Total => rhwp_wrap::PageNumberText::Total,
        crate::PageNumberText::CurrentOfTotal => rhwp_wrap::PageNumberText::CurrentOfTotal,
    }
}

fn engine_comment_paragraph(paragraph: &crate::CommentParagraph) -> rhwp_wrap::CommentParagraph {
    match paragraph {
        crate::CommentParagraph::Body(anchor) => rhwp_wrap::CommentParagraph::Body(body_paragraph(*anchor)),
        crate::CommentParagraph::Story(story) => rhwp_wrap::CommentParagraph::Story(engine_story_paragraph(*story)),
        crate::CommentParagraph::NestedCell(address) => rhwp_wrap::CommentParagraph::NestedCell(engine_nested_cell(address)),
        crate::CommentParagraph::Whole(story) => rhwp_wrap::CommentParagraph::Whole(story_screen_calls::engine_story(*story)),
        crate::CommentParagraph::InnerBox { holder, control, paragraph } => rhwp_wrap::CommentParagraph::InnerBox {
            holder: Box::new(engine_comment_paragraph(holder)), control: *control, paragraph: *paragraph,
        },
        crate::CommentParagraph::Note(holder) => rhwp_wrap::CommentParagraph::Note(Box::new(engine_comment_paragraph(holder))),
    }
}

fn engine_note_kind(kind: BodyNoteKind) -> rhwp_wrap::BodyNoteKind {
    match kind {
        BodyNoteKind::Footnote => rhwp_wrap::BodyNoteKind::Footnote,
        BodyNoteKind::Endnote => rhwp_wrap::BodyNoteKind::Endnote,
    }
}

fn body_field_error(error: rhwp_wrap::BodyFieldError) -> DocumentError {
    use rhwp_wrap::BodyFieldError::*;
    match error {
        NotFound | InvalidText => DocumentError::InvalidRange,
        UnsupportedContent => DocumentError::Unsupported,
        UpdateFailed | RecoveryFailed => DocumentError::EngineFailure,
    }
}

fn bookmark_error(error: rhwp_wrap::BodyBookmarkError) -> DocumentError {
    use rhwp_wrap::BodyBookmarkError::*;
    match error {
        NotFound | InvalidName | InvalidPosition => DocumentError::InvalidRange,
        DuplicateName | UnsupportedContent => DocumentError::Unsupported,
        UpdateFailed | RecoveryFailed => DocumentError::EngineFailure,
    }
}

fn engine_bookmark(address: BodyBookmarkAddress) -> rhwp_wrap::BodyBookmarkAddress {
    rhwp_wrap::BodyBookmarkAddress { anchor: body_paragraph(address.anchor), control: address.control }
}

fn app_bookmark(address: rhwp_wrap::BodyBookmarkAddress) -> BodyBookmarkAddress {
    BodyBookmarkAddress {
        anchor: Paragraph { section: address.anchor.section, index: address.anchor.paragraph },
        control: address.control,
    }
}

fn memo_error(error: rhwp_wrap::BodyMemoError) -> DocumentError {
    use rhwp_wrap::BodyMemoError::*;
    match error {
        NotFound | InvalidText => DocumentError::InvalidRange,
        UnsupportedContent => DocumentError::Unsupported,
        UpdateFailed | RecoveryFailed => DocumentError::EngineFailure,
    }
}

fn engine_memo(address: BodyMemoAddress) -> rhwp_wrap::BodyMemoAddress {
    rhwp_wrap::BodyMemoAddress {
        anchor: body_paragraph(address.anchor), control: address.control, field_id: address.field_id,
    }
}

fn footer_error(error: rhwp_wrap::HeaderFooterError) -> DocumentError {
    use rhwp_wrap::HeaderFooterError::*;
    match error {
        PageNotFound => DocumentError::InvalidPageRange,
        SectionNotFound | StoryNotFound | InvalidRange => DocumentError::InvalidRange,
        AlreadyDeclared => DocumentError::HeaderFooterAlreadyDeclared,
        AmbiguousDeclaration | UnsupportedContent => DocumentError::Unsupported,
        UpdateFailed | RecoveryFailed => DocumentError::EngineFailure,
    }
}

fn engine_cell(address: CellParagraph) -> rhwp_wrap::CellParagraph {
    rhwp_wrap::CellParagraph {
        table: engine_table(address.table),
        row: address.row,
        column: address.column,
        paragraph: address.paragraph,
    }
}

#[cfg(windows)]
pub(crate) fn merged_primary_paragraph_shape_ids(
    document: &Document, target: CellParagraph,
) -> Result<(u8, u16, u32), DocumentError> {
    document.merged_primary_paragraph_shape_ids(engine_cell(target)).map_err(edit_error)
}

fn table_row_dimensions(
    result: Result<rhwp_wrap::AppliedTableRowInsertion, rhwp_wrap::TableStructureError>,
) -> Result<TableDimensions, DocumentError> {
    use rhwp_wrap::TableStructureError::*;
    let inserted = result.map_err(|error| match error {
        TableNotFound | InvalidRowIndex => DocumentError::InvalidRange,
        UnsupportedContent => DocumentError::Unsupported,
        UpdateFailed | RecoveryFailed => DocumentError::EngineFailure,
    })?;
    Ok(TableDimensions { rows: inserted.rows, columns: inserted.columns })
}

fn page_border_setting_from_wrap(setting: &rhwp_wrap::PageBorderSetting) -> crate::PageBorderSetting {
    let entry = |entry: &rhwp_wrap::PageBorderEntry| crate::PageBorderEntry {
        lines: entry.lines.map(|line| crate::PageBorderLine { kind: line.kind, width: line.width, color: line.color }),
        paper_based: entry.paper_based,
        offsets: entry.offsets,
        header_inside: entry.header_inside,
        footer_inside: entry.footer_inside,
        fill: match &entry.fill {
            rhwp_wrap::PageFill::None => crate::PageFill::None,
            rhwp_wrap::PageFill::Colour { face, pattern } => crate::PageFill::Colour { face: *face, pattern: *pattern },
            rhwp_wrap::PageFill::Gradient(g) => crate::PageFill::Gradient(crate::TableGradient {
                start: g.start, end: g.end, kind: g.kind, angle: g.angle, center_x: g.center_x, center_y: g.center_y,
                blur: g.blur, blur_center: g.blur_center,
            }),
        },
        picture: entry.picture.as_ref().map(|p| crate::PageFillPicture {
            mode: p.mode, bytes: p.bytes.clone(), effect: p.effect, bright: p.bright, contrast: p.contrast,
        }),
        fill_area: entry.fill_area,
    };
    crate::PageBorderSetting {
        entries: [entry(&setting.entries[0]), entry(&setting.entries[1]), entry(&setting.entries[2])],
        border_pages: setting.border_pages,
        fill_pages: setting.fill_pages,
    }
}

fn page_border_setting_to_wrap(setting: &crate::PageBorderSetting) -> rhwp_wrap::PageBorderSetting {
    let entry = |entry: &crate::PageBorderEntry| rhwp_wrap::PageBorderEntry {
        lines: entry.lines.map(|line| rhwp_wrap::PageBorderLine { kind: line.kind, width: line.width, color: line.color }),
        paper_based: entry.paper_based,
        offsets: entry.offsets,
        header_inside: entry.header_inside,
        footer_inside: entry.footer_inside,
        fill: match &entry.fill {
            crate::PageFill::None => rhwp_wrap::PageFill::None,
            crate::PageFill::Colour { face, pattern } => rhwp_wrap::PageFill::Colour { face: *face, pattern: *pattern },
            crate::PageFill::Gradient(g) => rhwp_wrap::PageFill::Gradient(rhwp_wrap::TableGradient {
                start: g.start, end: g.end, kind: g.kind, angle: g.angle, center_x: g.center_x, center_y: g.center_y,
                blur: g.blur, blur_center: g.blur_center,
            }),
        },
        picture: entry.picture.as_ref().map(|p| rhwp_wrap::PageFillPicture {
            mode: p.mode, bytes: p.bytes.clone(), effect: p.effect, bright: p.bright, contrast: p.contrast,
        }),
        fill_area: entry.fill_area,
    };
    rhwp_wrap::PageBorderSetting {
        entries: [entry(&setting.entries[0]), entry(&setting.entries[1]), entry(&setting.entries[2])],
        border_pages: setting.border_pages,
        fill_pages: setting.fill_pages,
    }
}

fn engine_table_delimiter(delimiter: &crate::TableDelimiter) -> rhwp_wrap::TableDelimiter {
    match delimiter {
        crate::TableDelimiter::Auto => rhwp_wrap::TableDelimiter::Auto,
        crate::TableDelimiter::Tab => rhwp_wrap::TableDelimiter::Tab,
        crate::TableDelimiter::Comma => rhwp_wrap::TableDelimiter::Comma,
        crate::TableDelimiter::Spaces => rhwp_wrap::TableDelimiter::Spaces,
        crate::TableDelimiter::Text(text) => rhwp_wrap::TableDelimiter::Text(text.clone()),
        crate::TableDelimiter::LineDrawing => rhwp_wrap::TableDelimiter::LineDrawing,
    }
}

fn engine_table_page_break(mode: crate::TablePageBreak) -> rhwp_wrap::TablePageBreak {
    match mode {
        crate::TablePageBreak::None => rhwp_wrap::TablePageBreak::None,
        crate::TablePageBreak::Cell => rhwp_wrap::TablePageBreak::Cell,
        crate::TablePageBreak::Row => rhwp_wrap::TablePageBreak::Row,
    }
}

fn app_table_page_break(mode: rhwp_wrap::TablePageBreak) -> crate::TablePageBreak {
    match mode {
        rhwp_wrap::TablePageBreak::None => crate::TablePageBreak::None,
        rhwp_wrap::TablePageBreak::Cell => crate::TablePageBreak::Cell,
        rhwp_wrap::TablePageBreak::Row => crate::TablePageBreak::Row,
    }
}

/// 글자 바꾸기 over selected characters, as the wrapper converts them: the same count back.
pub(crate) fn convert_characters(chars: &[char], conversion: crate::CharacterConversion) -> Vec<char> {
    rhwp_wrap::convert_characters(chars, engine_character_conversion(conversion))
}

fn engine_character_conversion(conversion: crate::CharacterConversion) -> rhwp_wrap::CharacterConversion {
    match conversion {
        crate::CharacterConversion::Case(kind) => rhwp_wrap::CharacterConversion::Case(kind),
        crate::CharacterConversion::Width { full, targets } => rhwp_wrap::CharacterConversion::Width { full, targets },
        crate::CharacterConversion::Kana { katakana } => rhwp_wrap::CharacterConversion::Kana { katakana },
    }
}

fn engine_conversion_span(span: &crate::CellConversionSpan) -> rhwp_wrap::CellConversionSpan {
    match span {
        crate::CellConversionSpan::Text(range) => rhwp_wrap::CellConversionSpan::Text(rhwp_wrap::CellTextRange {
            paragraph: engine_cell(range.paragraph), bytes: range.bytes.clone(),
        }),
        crate::CellConversionSpan::Block { table, first, last } => rhwp_wrap::CellConversionSpan::Block {
            table: engine_table(*table), first: *first, last: *last,
        },
        crate::CellConversionSpan::NestedText { address, bytes } => rhwp_wrap::CellConversionSpan::NestedText(
            rhwp_wrap::NestedCellRange { address: engine_nested_cell(address), bytes: bytes.clone() },
        ),
        crate::CellConversionSpan::NestedBlock { cell, last } => rhwp_wrap::CellConversionSpan::NestedBlock {
            cell: engine_nested_cell(cell), last: *last,
        },
        crate::CellConversionSpan::Paragraphs { start, end } => rhwp_wrap::CellConversionSpan::Paragraphs {
            start: rhwp_wrap::CellTextPosition { paragraph: engine_cell(start.paragraph), byte: start.byte },
            end: rhwp_wrap::CellTextPosition { paragraph: engine_cell(end.paragraph), byte: end.byte },
        },
    }
}

fn engine_conversion_place(place: &crate::ConversionPlace) -> rhwp_wrap::ConversionPlace {
    match place {
        crate::ConversionPlace::Body(paragraph) => rhwp_wrap::ConversionPlace::Body(body_paragraph(*paragraph)),
        crate::ConversionPlace::Story { anchor, path } => rhwp_wrap::ConversionPlace::Story { anchor: body_paragraph(*anchor), path: path.clone() },
        crate::ConversionPlace::Attached { anchor, control, paragraph } => rhwp_wrap::ConversionPlace::Attached {
            anchor: body_paragraph(*anchor), control: *control, paragraph: *paragraph,
        },
    }
}

fn app_conversion_place(place: rhwp_wrap::ConversionPlace) -> crate::ConversionPlace {
    match place {
        rhwp_wrap::ConversionPlace::Body(paragraph) => crate::ConversionPlace::Body(app_paragraph(paragraph)),
        rhwp_wrap::ConversionPlace::Story { anchor, path } => crate::ConversionPlace::Story { anchor: app_paragraph(anchor), path },
        rhwp_wrap::ConversionPlace::Attached { anchor, control, paragraph } => crate::ConversionPlace::Attached {
            anchor: app_paragraph(anchor), control, paragraph,
        },
    }
}

pub(crate) fn engine_table(table: TableAddress) -> rhwp_wrap::TableAddress {
    rhwp_wrap::TableAddress { anchor: body_paragraph(table.anchor), control: table.control }
}

pub(crate) fn app_table(table: rhwp_wrap::TableAddress) -> TableAddress {
    TableAddress { anchor: app_paragraph(table.anchor), control: table.control }
}

fn app_cell_region(cell: rhwp_wrap::TableCellRegion) -> TableCellRegion {
    TableCellRegion {
        table: app_table(cell.table), row: cell.row, column: cell.column, bounds: page_rect(cell.bounds),
    }
}

pub(crate) fn app_cell(cell: rhwp_wrap::CellParagraph) -> CellParagraph {
    CellParagraph { table: app_table(cell.table), row: cell.row, column: cell.column, paragraph: cell.paragraph }
}

pub(crate) fn app_source_location(location: rhwp_wrap::DocumentSourceLocation) -> DocumentSourceLocation {
    match location {
        rhwp_wrap::DocumentSourceLocation::Body(paragraph) => DocumentSourceLocation::Body(app_paragraph(paragraph)),
        rhwp_wrap::DocumentSourceLocation::Cell(cell) => DocumentSourceLocation::Cell(app_cell(cell)),
    }
}

pub(crate) fn read_direct_cell_endnote(
    document: &Document, page: u32, x: f64, y: f64, expected: CellParagraph,
) -> Option<crate::DirectCellEndnoteText<'_>> {
    let source = document.direct_cell_endnote_selection_source(page, x, y, engine_cell(expected))?;
    Some(crate::DirectCellEndnoteText {
        address: crate::DirectCellEndnoteAddress {
            cell: app_cell(source.address.cell), control: source.address.control,
            paragraph: source.address.paragraph,
        },
        text: source.text,
    })
}

fn app_caret(rect: rhwp_wrap::CaretRect) -> PageCaretRect {
    PageCaretRect { page_index: rect.page_index, x: rect.x, y: rect.y, height: rect.height, turned: rect.turned }
}

fn engine_caret(caret: PageCaretRect) -> rhwp_wrap::CaretRect {
    rhwp_wrap::CaretRect { page_index: caret.page_index, x: caret.x, y: caret.y, height: caret.height, turned: caret.turned }
}

fn cell_geometry_error(error: rhwp_wrap::CellGeometryError) -> DocumentError {
    use rhwp_wrap::CellGeometryError::*;
    match error {
        ParagraphNotFound | InvalidPosition => DocumentError::InvalidRange,
        InvalidPoint => DocumentError::InvalidPoint,
        PageOutOfRange => DocumentError::InvalidPageRange,
        UnsupportedContent => DocumentError::Unsupported,
        GeometryUnavailable => DocumentError::EngineFailure,
    }
}

fn layout_error(error: LayoutDocumentError) -> DocumentError {
    match error {
        LayoutDocumentError::InvalidPageRange => DocumentError::InvalidPageRange,
        LayoutDocumentError::LayoutFailed => DocumentError::EngineFailure,
    }
}

fn read_error(_: ReadDocumentError) -> DocumentError {
    DocumentError::InvalidRange
}

/// The local date and time a 날짜/시간 코드 shows.
#[cfg(windows)]
fn local_moment() -> Option<rhwp_wrap::LocalMoment> {
    windows::core::link!("kernel32.dll" "system" fn GetLocalTime(time: *mut windows::Win32::Foundation::SYSTEMTIME) -> ());
    let mut time = windows::Win32::Foundation::SYSTEMTIME::default();
    unsafe { GetLocalTime(&mut time) };
    Some(rhwp_wrap::LocalMoment {
        year: time.wYear, month: time.wMonth, day: time.wDay, weekday: time.wDayOfWeek % 7, hour: time.wHour, minute: time.wMinute,
    })
}

#[cfg(not(windows))]
fn local_moment() -> Option<rhwp_wrap::LocalMoment> {
    None
}

fn open_error(error: OpenDocumentError) -> DocumentError {
    match error {
        OpenDocumentError::UnsupportedFormat => DocumentError::Unsupported,
        OpenDocumentError::ProtectedDocument => DocumentError::ProtectedDocument,
        OpenDocumentError::InvalidDocument => DocumentError::InvalidDocument,
        OpenDocumentError::OpenFailed => DocumentError::EngineFailure,
    }
}

fn encode_error(error: EncodeDocumentError) -> DocumentError {
    match error {
        EncodeDocumentError::ContentLoss => DocumentError::ContentLoss,
        EncodeDocumentError::SerializationFailed => DocumentError::EngineFailure,
    }
}

pub(crate) fn page_rect(rect: rhwp_wrap::Rect) -> PageRect {
    PageRect { x: rect.x, y: rect.y, width: rect.width, height: rect.height }
}

fn engine_background_parity(parity: crate::BackgroundParity) -> rhwp_wrap::BackgroundParity {
    match parity {
        crate::BackgroundParity::Even => rhwp_wrap::BackgroundParity::Even,
        crate::BackgroundParity::Odd => rhwp_wrap::BackgroundParity::Odd,
    }
}

fn engine_table_date_step(step: crate::model::TableDateStep) -> rhwp_wrap::TableDateStep {
    use crate::model::TableDateStep;
    match step {
        TableDateStep::Days(n) => rhwp_wrap::TableDateStep::Days(n),
        TableDateStep::Months(n) => rhwp_wrap::TableDateStep::Months(n),
        TableDateStep::Years(n) => rhwp_wrap::TableDateStep::Years(n),
    }
}

fn table_date_error(error: rhwp_wrap::TableDateFillError) -> DocumentError {
    match error {
        rhwp_wrap::TableDateFillError::InvalidRange => DocumentError::InvalidRange,
        rhwp_wrap::TableDateFillError::InvalidDate => DocumentError::InvalidTableDate,
        rhwp_wrap::TableDateFillError::Edit(error) => edit_error(error),
    }
}

fn engine_table_precision(precision: crate::model::TablePrecision) -> rhwp_wrap::TablePrecision {
    use crate::model::TablePrecision;
    match precision {
        TablePrecision::Integer => rhwp_wrap::TablePrecision::Integer,
        TablePrecision::OneDecimal => rhwp_wrap::TablePrecision::OneDecimal,
        TablePrecision::TwoDecimals => rhwp_wrap::TablePrecision::TwoDecimals,
        TablePrecision::General => rhwp_wrap::TablePrecision::General,
    }
}

fn table_calculation_error(error: rhwp_wrap::TableCalculationError) -> DocumentError {
    match error {
        rhwp_wrap::TableCalculationError::InvalidTarget => DocumentError::InvalidRange,
        rhwp_wrap::TableCalculationError::InvalidFormula => DocumentError::InvalidTableFormula,
        rhwp_wrap::TableCalculationError::Edit(error) => edit_error(error),
    }
}

fn app_body_object(owner: rhwp_wrap::BodyObjectAddress) -> BodyObjectAddress {
    BodyObjectAddress { anchor: app_paragraph(owner.anchor), control: owner.control }
}

fn app_object_geometry(found: rhwp_wrap::ObjectGeometry) -> crate::object_geometry::ObjectGeometry {
    use crate::object_geometry::ObjectKind as App;
    use rhwp_wrap::GeometryKind as Engine;
    let kind = match found.kind {
        Engine::Table => App::Table,
        Engine::Picture => App::Picture,
        Engine::Equation => App::Equation,
        Engine::Line => App::Line,
        Engine::Connector => App::Connector,
        Engine::Rectangle => App::Rectangle,
        Engine::TextBox => App::TextBox,
        Engine::Ellipse => App::Ellipse,
        Engine::Arc => App::Arc,
        Engine::Polygon => App::Polygon,
        Engine::Curve => App::Curve,
        Engine::Group => App::Group,
        Engine::Chart => App::Chart,
        Engine::Ole => App::Ole,
    };
    crate::object_geometry::ObjectGeometry {
        kind, width: found.width, height: found.height, inline: found.inline, locked: found.locked,
        size_protected: found.size_protected, rotation: found.rotation, over_text: found.over_text, link: found.link,
    }
}

fn engine_object_edit(edit: &crate::object_geometry::ObjectEdit) -> rhwp_wrap::ObjectEdit {
    use crate::object_geometry::{ConnectorEnd, DrawnKind as Kind, ObjectEdit as App};
    use rhwp_wrap::{DrawnKind, ObjectEdit as Engine};
    let end = |end: Option<ConnectorEnd>| end.map(|end| rhwp_wrap::ConnectorEnd {
        object: engine_body_object(end.object), leaf: end.leaf, side: end.side,
    });
    match edit {
        App::Move { objects, dx, dy, page, at, copy } => Engine::Move {
            objects: objects.iter().map(|object| engine_body_object(*object)).collect(), dx: *dx, dy: *dy, page: *page,
            at: at.as_ref().map(|(place, byte)| (engine_comment_paragraph(place), *byte)), copy: *copy,
        },
        App::Resize { object, dx, dy, width, height } =>
            Engine::Resize { object: engine_body_object(*object), dx: *dx, dy: *dy, width: *width, height: *height },
        App::Rotate { object, angle } => Engine::Rotate { object: engine_body_object(*object), angle: *angle },
        App::LineEnds { object, start, end: last, start_on, end_on } => Engine::LineEnds {
            object: engine_body_object(*object), start: *start, end: *last, start_on: end(*start_on), end_on: end(*end_on),
        },
        App::ConnectorKind { object, link } => Engine::ConnectorKind { object: engine_body_object(*object), link: *link },
        App::Points { object, points, closed } =>
            Engine::Points { object: engine_body_object(*object), points: points.clone(), closed: *closed },
        App::Draw(shape) => Engine::Draw(rhwp_wrap::DrawnShape {
            kind: match shape.kind {
                Kind::Line => DrawnKind::Line,
                Kind::Rectangle { round } => DrawnKind::Rectangle { round },
                Kind::Ellipse => DrawnKind::Ellipse,
                Kind::Arc => DrawnKind::Arc,
                Kind::Polygon { closed } => DrawnKind::Polygon { closed },
                Kind::Curve => DrawnKind::Curve,
                Kind::TextBox { vertical } => DrawnKind::TextBox { vertical },
                Kind::Connector { link, start, end: last } => DrawnKind::Connector { link, start: end(start), end: end(last) },
            },
            page: shape.page, points: shape.points.clone(),
        }),
        App::Picture { page, left, top, width, height, bytes } => Engine::Picture {
            page: *page, left: *left, top: *top, width: *width, height: *height, bytes: bytes.clone(),
        },
    }
}

fn linked_body_object(owner: rhwp_wrap::BodyObjectAddress) -> BodyObjectAddress {
    BodyObjectAddress { anchor: Paragraph { section: owner.anchor.section, index: owner.anchor.paragraph }, control: owner.control }
}

fn engine_body_object(owner: BodyObjectAddress) -> rhwp_wrap::BodyObjectAddress {
    rhwp_wrap::BodyObjectAddress {
        anchor: rhwp_wrap::BodyParagraph { section: owner.anchor.section, paragraph: owner.anchor.index },
        control: owner.control,
    }
}

fn engine_cell_text_box(owner: crate::CellTextBoxAddress) -> rhwp_wrap::CellTextBoxAddress {
    rhwp_wrap::CellTextBoxAddress {
        table: engine_body_object(owner.table), cell: owner.cell, paragraph: owner.paragraph, control: owner.control,
    }
}

fn picture_address(owner: BodyObjectAddress) -> rhwp_wrap::PictureAddress {
    rhwp_wrap::PictureAddress { anchor: body_paragraph(owner.anchor), control: owner.control }
}

fn picture_error(error: rhwp_wrap::PictureError) -> DocumentError {
    use rhwp_wrap::PictureError::*;
    match error {
        ParagraphNotFound | PictureNotFound | InvalidPosition => DocumentError::InvalidRange,
        InvalidPng | ImageLoadFailed => DocumentError::InvalidImage,
        ImageLimit => DocumentError::ImageLimit,
        InvalidSize => DocumentError::InvalidPageGeometry,
        UnsupportedContent => DocumentError::Unsupported,
        UpdateFailed | RecoveryFailed => DocumentError::EngineFailure,
    }
}

pub(crate) fn edit_error(error: EditDocumentError) -> DocumentError {
    match error {
        EditDocumentError::ParagraphNotFound | EditDocumentError::InvalidRange
        | EditDocumentError::InvalidTableSize => DocumentError::InvalidRange,
        EditDocumentError::UnsupportedContent => DocumentError::Unsupported,
        EditDocumentError::EditFailed | EditDocumentError::RecoveryFailed => {
            DocumentError::EngineFailure
        }
    }
}

fn returned_caret(edit: rhwp_wrap::AppliedEdit) -> Result<TextPosition, DocumentError> {
    edit.insertion_end.map(app_position).ok_or(DocumentError::EngineFailure)
}

fn app_position(position: rhwp_wrap::TextPosition) -> TextPosition {
    TextPosition { paragraph: app_paragraph(position.paragraph), byte: position.byte }
}

fn app_cross_reference_target(item: rhwp_wrap::CrossReferenceTarget) -> crate::CrossReferenceTarget {
    crate::CrossReferenceTarget {
        kind: item.kind, target: item.target, label: item.label, number: item.number, text: item.text, at: app_position(item.at),
        block: item.block, page: item.page,
    }
}

fn app_link_places(places: rhwp_wrap::LinkPlaces) -> crate::bookmark_editing::LinkPlaces {
    let branch = |places: Vec<rhwp_wrap::LinkPlace>| places.into_iter().map(|place| crate::bookmark_editing::LinkPlace {
        label: place.label, level: place.level, target: place.target, position: app_position(place.position),
    }).collect();
    crate::bookmark_editing::LinkPlaces {
        bookmarks: branch(places.bookmarks), outlines: branch(places.outlines), tables: branch(places.tables),
        pictures: branch(places.pictures), equations: branch(places.equations),
    }
}

fn engine_field_input(spec: crate::FieldInputSpec) -> rhwp_wrap::FieldInput {
    use crate::FieldInputSpec as S;
    use rhwp_wrap::FieldInput as F;
    match spec {
        S::ClickHere { guide, memo, name } => F::ClickHere { guide, memo, name },
        S::UserInfo { command, shown } => F::UserInfo { command, shown },
        S::Summary { command, shown } => F::Summary { command, shown },
        S::DocDate { command, format, shown } => F::DocDate { command, format, shown },
        S::Date { command, format, shown } => F::Date { command, format, shown },
        S::Path { command, shown } => F::Path { command, shown },
    }
}

fn app_field_input(input: rhwp_wrap::FieldInput) -> crate::FieldInputSpec {
    use crate::FieldInputSpec as S;
    use rhwp_wrap::FieldInput as F;
    match input {
        F::ClickHere { guide, memo, name } => S::ClickHere { guide, memo, name },
        F::UserInfo { command, shown } => S::UserInfo { command, shown },
        F::Summary { command, shown } => S::Summary { command, shown },
        F::DocDate { command, format, shown } => S::DocDate { command, format, shown },
        F::Date { command, format, shown } => S::Date { command, format, shown },
        F::Path { command, shown } => S::Path { command, shown },
    }
}

fn engine_position(position: TextPosition) -> rhwp_wrap::TextPosition {
    rhwp_wrap::TextPosition { paragraph: body_paragraph(position.paragraph), byte: position.byte }
}

fn colour_ref([r, g, b]: [u8; 3]) -> u32 {
    u32::from(r) | (u32::from(g) << 8) | (u32::from(b) << 16)
}

fn colour_rgb(value: u32) -> [u8; 3] {
    [value as u8, (value >> 8) as u8, (value >> 16) as u8]
}

fn app_presentation(value: rhwp_wrap::Presentation) -> crate::Presentation {
    let fill = value.fill;
    crate::Presentation {
        effect: value.effect.min(19) as u8,
        sound: value.sound,
        invert_text: value.invert_text,
        autoshow: value.autoshow,
        show_time: value.show_time,
        apply_to: value.apply_to,
        fill: crate::PresentationFill {
            color: fill.color.map(|color| crate::PresentationColor {
                face: colour_rgb(color.face), hatch: colour_rgb(color.hatch), hatch_style: color.hatch_style, alpha: color.alpha,
            }),
            gradation: fill.gradation.map(|gradation| crate::PresentationGradation {
                kind: gradation.kind, angle: gradation.angle, center_x: gradation.center_x, center_y: gradation.center_y,
                step: gradation.step, step_center: gradation.step_center,
                colors: gradation.colors.into_iter().map(colour_rgb).collect(), alpha: gradation.alpha,
            }),
            image: fill.image.map(|image| crate::PresentationImage {
                asset: image.bin_data_id, mode: image.mode, bright: image.bright, contrast: image.contrast,
                effect: image.effect, alpha: image.alpha,
            }),
        },
    }
}

fn engine_presentation(value: crate::Presentation) -> rhwp_wrap::Presentation {
    let fill = value.fill;
    rhwp_wrap::Presentation {
        effect: value.effect.into(),
        sound: value.sound,
        invert_text: value.invert_text,
        autoshow: value.autoshow,
        show_time: value.show_time,
        apply_to: value.apply_to,
        fill: rhwp_wrap::PresentationFill {
            color: fill.color.map(|color| rhwp_wrap::PresentationColor {
                face: colour_ref(color.face), hatch: colour_ref(color.hatch), hatch_style: color.hatch_style, alpha: color.alpha,
            }),
            gradation: fill.gradation.map(|gradation| rhwp_wrap::PresentationGradation {
                kind: gradation.kind, angle: gradation.angle, center_x: gradation.center_x, center_y: gradation.center_y,
                step: gradation.step, step_center: gradation.step_center,
                colors: gradation.colors.into_iter().map(colour_ref).collect(), alpha: gradation.alpha,
            }),
            image: fill.image.map(|image| rhwp_wrap::PresentationImage {
                bin_data_id: image.asset, mode: image.mode, bright: image.bright, contrast: image.contrast,
                effect: image.effect, alpha: image.alpha,
            }),
        },
    }
}

fn engine_section_settings(settings: crate::SectionSettings) -> rhwp_wrap::SectionSettings {
    rhwp_wrap::SectionSettings {
        page_start: match settings.page_start {
            crate::SectionPageStart::Continue => rhwp_wrap::SectionPageStart::Continue,
            crate::SectionPageStart::Odd => rhwp_wrap::SectionPageStart::Odd,
            crate::SectionPageStart::Even => rhwp_wrap::SectionPageStart::Even,
            crate::SectionPageStart::Number(number) => rhwp_wrap::SectionPageStart::Number(number),
        },
        picture_start: settings.picture_start,
        table_start: settings.table_start,
        equation_start: settings.equation_start,
        hide_first_header: settings.hide_first_header,
        hide_first_footer: settings.hide_first_footer,
        hide_first_master_page: settings.hide_first_master_page,
        hide_first_border: settings.hide_first_border,
        hide_first_fill: settings.hide_first_fill,
        hide_empty_lines: settings.hide_empty_lines,
        column_spacing: rhwp_wrap::PageLength(settings.column_spacing.0),
    }
}

fn app_weight(value: rhwp_wrap::FontWeight) -> FontWeight {
    match value {
        rhwp_wrap::FontWeight::Regular => FontWeight::Regular,
        rhwp_wrap::FontWeight::Bold => FontWeight::Bold,
    }
}

fn app_slant(value: rhwp_wrap::FontSlant) -> FontSlant {
    match value {
        rhwp_wrap::FontSlant::Upright => FontSlant::Upright,
        rhwp_wrap::FontSlant::Italic => FontSlant::Italic,
    }
}

fn app_underline(value: rhwp_wrap::BodyUnderline) -> BodyUnderline {
    match value {
        rhwp_wrap::BodyUnderline::Off => BodyUnderline::Off,
        rhwp_wrap::BodyUnderline::Single => BodyUnderline::Single,
        rhwp_wrap::BodyUnderline::Other => BodyUnderline::Other,
    }
}

fn character_query_error(error: rhwp_wrap::CharacterFormatQueryError) -> DocumentError {
    use rhwp_wrap::CharacterFormatQueryError::*;
    match error {
        ParagraphNotFound | InvalidPosition => DocumentError::InvalidRange,
        UnsupportedContent => DocumentError::Unsupported,
    }
}

fn page_setup_error(error: rhwp_wrap::PageSetupError) -> DocumentError {
    use rhwp_wrap::PageSetupError::*;
    match error {
        SectionNotFound => DocumentError::InvalidRange,
        InvalidGeometry => DocumentError::InvalidPageGeometry,
        UnsupportedContent => DocumentError::Unsupported,
        UpdateFailed | RecoveryFailed => DocumentError::EngineFailure,
    }
}

fn app_page_setup(setup: rhwp_wrap::SectionPageSetup) -> SectionPageSetup {
    let margins = setup.margins;
    SectionPageSetup {
        paper_width: PageLength(setup.paper_width.0),
        paper_height: PageLength(setup.paper_height.0),
        orientation: match setup.orientation {
            rhwp_wrap::PageOrientation::Portrait => PageOrientation::Portrait,
            rhwp_wrap::PageOrientation::Landscape => PageOrientation::Landscape,
        },
        margins: PageMargins {
            left: PageLength(margins.left.0),
            right: PageLength(margins.right.0),
            top: PageLength(margins.top.0),
            bottom: PageLength(margins.bottom.0),
            header: PageLength(margins.header.0),
            footer: PageLength(margins.footer.0),
            gutter: PageLength(margins.gutter.0),
        },
    }
}

pub(crate) fn engine_page_setup(setup: SectionPageSetup) -> rhwp_wrap::SectionPageSetup {
    let margins = setup.margins;
    rhwp_wrap::SectionPageSetup {
        paper_width: rhwp_wrap::PageLength(setup.paper_width.0),
        paper_height: rhwp_wrap::PageLength(setup.paper_height.0),
        orientation: match setup.orientation {
            PageOrientation::Portrait => rhwp_wrap::PageOrientation::Portrait,
            PageOrientation::Landscape => rhwp_wrap::PageOrientation::Landscape,
        },
        margins: rhwp_wrap::PageMargins {
            left: rhwp_wrap::PageLength(margins.left.0),
            right: rhwp_wrap::PageLength(margins.right.0),
            top: rhwp_wrap::PageLength(margins.top.0),
            bottom: rhwp_wrap::PageLength(margins.bottom.0),
            header: rhwp_wrap::PageLength(margins.header.0),
            footer: rhwp_wrap::PageLength(margins.footer.0),
            gutter: rhwp_wrap::PageLength(margins.gutter.0),
        },
    }
}

fn table_structure_error(error: rhwp_wrap::TableStructureError) -> DocumentError {
    use rhwp_wrap::TableStructureError::*;
    match error {
        TableNotFound | InvalidRowIndex => DocumentError::InvalidRange,
        UnsupportedContent => DocumentError::Unsupported,
        UpdateFailed | RecoveryFailed => DocumentError::EngineFailure,
    }
}

fn nested_span_request(
    path: &crate::view_preferences::CellTablePath, edit: crate::model::TableSpanEdit,
) -> Option<(rhwp_wrap::NestedTableAddress, u16, u16, Option<u16>)> {
    use crate::model::TableSpanEdit;
    let [owner] = path.owners() else { return None };
    let parent = engine_cell(CellParagraph {
        table: path.root(), row: owner.cell.row, column: owner.cell.column, paragraph: owner.paragraph as usize,
    });
    let address = rhwp_wrap::NestedTableAddress { parent, control: owner.control as usize };
    let (row, column, last_column) = match edit {
        TableSpanEdit::Merge { start: (row, column), end: (last_row, last_column) } if row == last_row => {
            (row, column, Some(last_column))
        }
        TableSpanEdit::Split { cell: (row, column) } => (row, column, None),
        _ => return None,
    };
    Some((address, row, column, last_column))
}

fn read_positionable_master(document: &Document, section: usize) -> Result<rhwp_wrap::MasterPageText, DocumentError> {
    document.section_master_text(section).map_err(page_setup_error)?
        .filter(|master| !master.text.is_empty() && !master.text.chars().any(char::is_control))
        .ok_or(DocumentError::Unsupported)
}

impl DocumentEngine for RhwpWrap {
    type Document = Document;
    type Checkpoint = DocumentCheckpoint;
    type PageHideTarget = PageHideTarget;
    type BodyPageRemovalTarget = BodyPageRemovalTarget;

    fn paragraph_tabs(&self, document: &Document, paragraph: Paragraph) -> Result<ParagraphTabs, DocumentError> {
        let tabs = document.body_paragraph_tabs(body_paragraph(paragraph)).map_err(edit_error)?;
        Ok(ParagraphTabs {
            stops: tabs.stops.into_iter().map(|stop| ParagraphTabStop {
                position: stop.position, alignment: stop.alignment, leader: stop.leader,
            }).collect(),
            auto_left: tabs.auto_left,
            auto_right: tabs.auto_right,
        })
    }

    fn set_paragraph_tabs(
        &self, document: &mut Document, paragraph: Paragraph, tabs: ParagraphTabs,
    ) -> Result<bool, DocumentError> {
        let tabs = rhwp_wrap::ParagraphTabs {
            stops: tabs.stops.into_iter().map(|stop| rhwp_wrap::ParagraphTabStop {
                position: stop.position, alignment: stop.alignment, leader: stop.leader,
            }).collect(),
            auto_left: tabs.auto_left,
            auto_right: tabs.auto_right,
        };
        document.set_body_paragraph_tabs(body_paragraph(paragraph), tabs)
            .map(|edit| edit.changed).map_err(edit_error)
    }

    fn paragraph_style(&self, document: &Document, paragraph: Paragraph) -> Result<u8, DocumentError> {
        document.body_paragraph_style(body_paragraph(paragraph)).map_err(edit_error)
    }

    fn next_paragraph_style(&self, document: &Document, style: u8) -> Result<Option<u8>, DocumentError> {
        document.next_paragraph_style(style).map_err(edit_error)
    }

    fn set_next_paragraph_style(
        &self, document: &mut Document, style: u8, next: u8,
    ) -> Result<bool, DocumentError> {
        document.set_next_paragraph_style(style, next).map_err(edit_error)
    }

    fn paragraph_style_declarations(&self, document: &Document) -> Result<Vec<(u8, String)>, DocumentError> {
        Ok(document.paragraph_style_declarations())
    }

    fn delete_unused_character_style(&self, doc: &mut Document, id: u8) -> Result<(), DocumentError> {
        doc.delete_unused_character_style(id).map_err(edit_error)
    }

    fn delete_unused_paragraph_style(&self, doc: &mut Document, id: u8) -> Result<(), DocumentError> {
        doc.delete_unused_paragraph_style(id).map_err(edit_error)
    }

    fn move_paragraph_style(&self, doc: &mut Document, from: u8, to: u8) -> Result<bool, DocumentError> {
        doc.move_paragraph_style(from, to).map_err(edit_error)
    }

    fn nested_leaf_style_alignment(
        &self, document: &Document, address: &crate::NestedCellAddress, id: u8,
    ) -> Result<(u16, ParagraphAlignment), DocumentError> {
        document.nested_leaf_style_alignment(&engine_nested_cell(address), id)
            .map(|(shape, value)| (shape, app_paragraph_alignment(value))).map_err(edit_error)
    }

    fn set_nested_leaf_style_alignment(
        &self, document: &mut Document, address: &crate::NestedCellAddress, id: u8, shape: u16, value: ParagraphAlignment,
    ) -> Result<bool, DocumentError> {
        document.set_nested_leaf_style_alignment(&engine_nested_cell(address), id, shape, engine_paragraph_alignment(value))
            .map_err(edit_error)
    }

    fn plain_body_style_alignment(&self, document: &Document, id: u8) -> Result<(u16, ParagraphAlignment), DocumentError> {
        document.plain_body_style_alignment(id)
            .map(|(shape, alignment)| (shape, app_paragraph_alignment(alignment)))
            .map_err(edit_error)
    }

    fn set_plain_body_style_alignment(
        &self, document: &mut Document, id: u8, shape: u16, alignment: ParagraphAlignment,
    ) -> Result<bool, DocumentError> {
        document.set_plain_body_style_alignment(id, shape, engine_paragraph_alignment(alignment)).map_err(edit_error)
    }

    fn rename_character_style(&self, document: &mut Document, id: u8, name: &str) -> Result<bool, DocumentError> {
        document.rename_character_style(id, name).map_err(edit_error)
    }

    fn rename_paragraph_style(&self, document: &mut Document, id: u8, name: &str) -> Result<bool, DocumentError> {
        document.rename_paragraph_style(id, name).map_err(edit_error)
    }

    fn character_style_declarations(&self, document: &Document) -> Result<Vec<(u8, String)>, DocumentError> {
        Ok(document.character_style_declarations())
    }

    fn apply_character_style(
        &self, document: &mut Document, selection: crate::CharacterStyleSelection, style: u8,
    ) -> Result<bool, DocumentError> {
        use crate::CharacterStyleSelection;
        use rhwp_wrap::CharacterStyleRange;

        let bytes = |anchor: usize, caret: usize| anchor.min(caret)..anchor.max(caret);
        let target = match selection {
            CharacterStyleSelection::Body { anchor, caret } => {
                if anchor.paragraph != caret.paragraph || anchor.byte == caret.byte {
                    return Err(DocumentError::InvalidRange);
                }
                CharacterStyleRange::Body(rhwp_wrap::TextRange {
                    paragraph: body_paragraph(anchor.paragraph),
                    bytes: bytes(anchor.byte, caret.byte),
                })
            }
            CharacterStyleSelection::NestedCell { address, anchor, caret } => {
                CharacterStyleRange::NestedCell(rhwp_wrap::NestedCellRange {
                    address: engine_nested_cell(&address), bytes: bytes(anchor, caret),
                })
            }
        };
        document.apply_character_style(target, style).map_err(edit_error)
    }

    fn create_body_character_style(
        &self, document: &mut Document, range: crate::TextRange, name: &str,
    ) -> Result<u8, DocumentError> {
        document.create_body_character_style(rhwp_wrap::TextRange {
            paragraph: body_paragraph(range.paragraph), bytes: range.bytes,
        }, name).map_err(edit_error)
    }

    fn create_paragraph_style(&self, document: &mut Document, source: u8, name: &str) -> Result<u8, DocumentError> {
        document.create_paragraph_style(source, name).map_err(edit_error)
    }

    #[cfg(windows)]
    fn import_portable_styles(
        &self, document: &mut Document, styles: &crate::model::PortableStyles,
        saved_format: Option<DocumentFormat>,
    ) -> Result<Vec<u8>, DocumentError> {
        let saved_format = saved_format.map(|format| match format {
            DocumentFormat::Hwp => rhwp_wrap::DocumentFormat::Hwp,
            DocumentFormat::Hwpx => rhwp_wrap::DocumentFormat::Hwpx,
        });
        let styles = engine_calls::engine_portable_styles(styles);
        document.import_portable_styles_with_validation_format(&styles, saved_format).map_err(edit_error)
    }

    fn import_paragraph_style(
        &self, document: &mut Document, source: &Document, style: u8, name: &str,
    ) -> Result<u8, DocumentError> {
        // N011: reuse exact target resources first, then append the missing
        // basic border, tab, numbering, bullet and shape records.
        document.import_paragraph_style_with_resources(source, style, name).map_err(edit_error)
    }

    fn import_character_style(
        &self, document: &mut Document, source: &Document, style: u8, name: &str,
    ) -> Result<u8, DocumentError> {
        document.import_character_style_with_resources(source, style, name).map_err(edit_error)
    }

    fn set_paragraph_style(
        &self, document: &mut Document, paragraph: Paragraph, style_id: u8,
    ) -> Result<bool, DocumentError> {
        document.set_body_paragraph_style(body_paragraph(paragraph), style_id)
            .map(|edit| edit.changed).map_err(edit_error)
    }

    fn paragraph_alignment(&self, document: &Document, paragraph: Paragraph) -> Result<ParagraphAlignment, DocumentError> {
        document.body_paragraph_alignment(body_paragraph(paragraph)).map(app_paragraph_alignment).map_err(edit_error)
    }

    fn set_paragraph_alignment(
        &self, document: &mut Document, paragraph: Paragraph, alignment: ParagraphAlignment,
    ) -> Result<bool, DocumentError> {
        document.set_body_paragraph_alignment(body_paragraph(paragraph), engine_paragraph_alignment(alignment))
            .map(|edit| edit.changed).map_err(edit_error)
    }

    fn paragraph_numbering_definition_count(&self, document: &Document) -> u16 {
        document.paragraph_numbering_definition_count()
    }

    fn new_basic_bullet_characters(&self, document: &Document, paragraph: Paragraph) -> Result<Vec<char>, DocumentError> {
        document.new_basic_bullet_characters(body_paragraph(paragraph)).map_err(edit_error)
    }

    fn create_basic_bullet(&self, document: &mut Document, paragraph: Paragraph, character: char) -> Result<u16, DocumentError> {
        document.create_basic_bullet(body_paragraph(paragraph), character).map_err(edit_error)
    }

    fn paragraph_solid_border(&self, doc: &Document, paragraph: Paragraph) -> Result<Option<[u8; 3]>, DocumentError> {
        doc.body_paragraph_solid_border(body_paragraph(paragraph)).map_err(edit_error)
    }

    fn set_paragraph_solid_border(&self, doc: &mut Document, paragraph: Paragraph, color: [u8; 3]) -> Result<bool, DocumentError> {
        doc.set_body_paragraph_solid_border(body_paragraph(paragraph), color).map(|edit| edit.changed).map_err(edit_error)
    }

    fn paragraph_frame(&self, doc: &Document, paragraph: Paragraph) -> Result<crate::ParagraphFrame, DocumentError> {
        let frame = doc.body_paragraph_frame(body_paragraph(paragraph)).map_err(edit_error)?;
        Ok(crate::ParagraphFrame {
            sides: frame.sides, fill: frame.fill, pattern: frame.pattern, spacing: frame.spacing,
            connect: frame.connect, ignore_margin: frame.ignore_margin,
        })
    }

    fn set_paragraph_frame(&self, doc: &mut Document, paragraph: Paragraph, frame: crate::ParagraphFrame) -> Result<bool, DocumentError> {
        let frame = rhwp_wrap::ParagraphFrame {
            sides: frame.sides, fill: frame.fill, pattern: frame.pattern, spacing: frame.spacing,
            connect: frame.connect, ignore_margin: frame.ignore_margin,
        };
        doc.set_body_paragraph_frame(body_paragraph(paragraph), frame).map(|edit| edit.changed).map_err(edit_error)
    }

    fn paragraph_solid_background(&self, doc: &Document, paragraph: Paragraph) -> Result<Option<[u8; 3]>, DocumentError> {
        doc.body_paragraph_solid_background(body_paragraph(paragraph)).map_err(edit_error)
    }

    fn set_paragraph_solid_background(&self, doc: &mut Document, paragraph: Paragraph, color: [u8; 3]) -> Result<bool, DocumentError> {
        doc.set_body_paragraph_solid_background(body_paragraph(paragraph), color)
            .map(|edit| edit.changed).map_err(edit_error)
    }

    fn clear_paragraph_solid_background(&self, doc: &mut Document, paragraph: Paragraph) -> Result<bool, DocumentError> {
        doc.clear_body_paragraph_solid_background(body_paragraph(paragraph)).map(|edit| edit.changed).map_err(edit_error)
    }

    fn clear_paragraph_solid_border(&self, doc: &mut Document, paragraph: Paragraph) -> Result<bool, DocumentError> {
        doc.clear_body_paragraph_solid_border(body_paragraph(paragraph)).map(|edit| edit.changed).map_err(edit_error)
    }

    fn paragraph_bullet_declarations(&self, document: &Document) -> Vec<(u16, char)> {
        document.paragraph_bullet_declarations()
    }

    fn paragraph_numbering_previews(&self, document: &Document) -> Vec<(u16, String)> {
        document.paragraph_numbering_previews()
    }

    fn presentation_sections(&self, document: &Document) -> Result<Vec<Option<crate::Presentation>>, DocumentError> {
        let sections = document.presentation_sections().map_err(edit_error)?;
        Ok(sections.into_iter().map(|section| section.map(app_presentation)).collect())
    }

    fn presentation_asset(&self, document: &Document, id: u16) -> Option<Vec<u8>> {
        document.presentation_asset(id)
    }

    fn set_presentation_sections(
        &self, document: &mut Document, sections: std::ops::Range<usize>, value: Option<crate::Presentation>,
        assets: Vec<crate::PresentationAsset>,
    ) -> Result<bool, DocumentError> {
        let assets: Vec<_> = assets.iter().map(|asset| match asset {
            crate::PresentationAsset::Picture { bytes, extension } => rhwp_wrap::PresentationAsset::Picture(bytes, extension),
            crate::PresentationAsset::Sound(bytes) => rhwp_wrap::PresentationAsset::Sound(bytes),
        }).collect();
        document.set_presentation_sections(sections, value.map(engine_presentation), &assets).map_err(edit_error)
    }

    fn section_settings(&self, document: &Document, section: usize) -> Result<crate::SectionSettings, DocumentError> {
        let settings = document.section_settings(section).map_err(edit_error)?;
        Ok(crate::SectionSettings {
            page_start: match settings.page_start {
                rhwp_wrap::SectionPageStart::Continue => crate::SectionPageStart::Continue,
                rhwp_wrap::SectionPageStart::Odd => crate::SectionPageStart::Odd,
                rhwp_wrap::SectionPageStart::Even => crate::SectionPageStart::Even,
                rhwp_wrap::SectionPageStart::Number(number) => crate::SectionPageStart::Number(number),
            },
            picture_start: settings.picture_start,
            table_start: settings.table_start,
            equation_start: settings.equation_start,
            hide_first_header: settings.hide_first_header,
            hide_first_footer: settings.hide_first_footer,
            hide_first_master_page: settings.hide_first_master_page,
            hide_first_border: settings.hide_first_border,
            hide_first_fill: settings.hide_first_fill,
            hide_empty_lines: settings.hide_empty_lines,
            column_spacing: crate::PageLength(settings.column_spacing.0),
        })
    }

    fn set_section_settings(
        &self, document: &mut Document, section: usize, settings: crate::SectionSettings,
    ) -> Result<bool, DocumentError> {
        document.set_section_settings(section, engine_section_settings(settings)).map_err(edit_error)
    }

    fn set_selected_sections_settings(
        &self, document: &mut Document, first: usize, last: usize, settings: crate::SectionSettings,
    ) -> Result<bool, DocumentError> {
        document.set_selected_sections_settings(first, last, engine_section_settings(settings)).map_err(edit_error)
    }

    fn text_direction(
        &self, document: &Document, target: &crate::TextDirectionTarget,
    ) -> Result<(crate::TextDirection, bool), DocumentError> {
        text_direction::read(document, target)
    }

    fn set_text_direction(
        &self, document: &mut Document, target: &crate::TextDirectionTarget, direction: crate::TextDirection, vertical_headers: bool,
    ) -> Result<(bool, Option<TextPosition>), DocumentError> {
        text_direction::write(document, target, direction, vertical_headers)
    }

    fn set_selected_text_section_settings(
        &self, document: &mut Document, start: TextPosition, end: TextPosition, settings: crate::SectionSettings,
    ) -> Result<TextPosition, DocumentError> {
        document.set_selected_text_section_settings(engine_position(start), engine_position(end), engine_section_settings(settings))
            .map(app_position).map_err(edit_error)
    }

    fn paragraph_bullet(&self, document: &Document, paragraph: Paragraph) -> Result<Option<u16>, DocumentError> {
        document.body_paragraph_bullet(body_paragraph(paragraph)).map_err(edit_error)
    }

    fn set_paragraph_bullet(
        &self, document: &mut Document, paragraph: Paragraph, definition: Option<u16>,
    ) -> Result<bool, DocumentError> {
        document.set_body_paragraph_bullet(body_paragraph(paragraph), definition)
            .map(|edit| edit.changed).map_err(edit_error)
    }

    fn paragraph_numbering(&self, document: &Document, paragraph: Paragraph) -> Result<Option<ParagraphNumbering>, DocumentError> {
        let numbering = document.body_paragraph_numbering(body_paragraph(paragraph)).map_err(edit_error)?;
        Ok(numbering.map(|value| ParagraphNumbering {
            definition_id: value.definition_id,
            level: value.level,
        }))
    }

    fn paragraph_outline(&self, document: &Document, paragraph: Paragraph) -> Result<crate::ParagraphOutline, DocumentError> {
        let outline = document.body_paragraph_outline(body_paragraph(paragraph)).map_err(edit_error)?;
        let available_levels = (0..10).filter(|&level| outline.supports_level(level))
            .fold(0_u16, |mask, level| mask | (1 << level));
        Ok(crate::ParagraphOutline::new(outline.definition_id, outline.level, available_levels))
    }

    fn basic_numbering_is_supported(&self, document: &Document, paragraph: Paragraph) -> bool {
        document.basic_numbering_is_supported(body_paragraph(paragraph))
    }

    fn cloneable_basic_numberings(&self, document: &Document) -> Result<Vec<u16>, DocumentError> {
        document.cloneable_basic_numberings().map_err(edit_error)
    }

    fn clone_basic_numbering(
        &self, document: &mut Document, paragraph: Paragraph, source: u16, level: u8,
    ) -> Result<u16, DocumentError> {
        document.clone_basic_numbering(body_paragraph(paragraph), source, level).map_err(edit_error)
    }

    fn create_basic_numbering(
        &self, document: &mut Document, paragraph: Paragraph, numbering: crate::BasicNumbering,
    ) -> Result<u16, DocumentError> {
        let numbering = rhwp_wrap::BasicNumbering {
            pattern: match numbering.pattern {
                crate::BasicNumberingPattern::Decimal => rhwp_wrap::BasicNumberingPattern::Decimal,
                crate::BasicNumberingPattern::Parenthesized => rhwp_wrap::BasicNumberingPattern::Parenthesized,
                crate::BasicNumberingPattern::ClosingParenthesis => rhwp_wrap::BasicNumberingPattern::ClosingParenthesis,
            },
            level: numbering.level,
            start: numbering.start,
        };
        document.create_basic_numbering(body_paragraph(paragraph), numbering).map_err(edit_error)
    }

    fn create_default_numbering(&self, document: &mut Document, paragraph: Paragraph, level: u8) -> Result<u16, DocumentError> {
        document.create_default_numbering(body_paragraph(paragraph), level).map_err(edit_error)
    }

    fn restart_numbering(
        &self, document: &mut Document, paragraph: Paragraph, source: u16, level: u8,
    ) -> Result<u16, DocumentError> {
        document.restart_numbering(body_paragraph(paragraph), source, level).map_err(edit_error)
    }

    fn set_paragraph_outline(
        &self, document: &mut Document, paragraph: Paragraph, level: Option<u8>,
    ) -> Result<bool, DocumentError> {
        document.set_body_paragraph_outline(body_paragraph(paragraph), level)
            .map(|edit| edit.changed).map_err(edit_error)
    }

    fn set_paragraph_numbering(
        &self, document: &mut Document, paragraph: Paragraph, numbering: Option<ParagraphNumbering>,
    ) -> Result<bool, DocumentError> {
        let numbering = numbering.map(|value| rhwp_wrap::ParagraphNumbering {
            definition_id: value.definition_id,
            level: value.level,
        });
        document.set_body_paragraph_numbering(body_paragraph(paragraph), numbering)
            .map(|edit| edit.changed).map_err(edit_error)
    }

    fn body_percent_line_spacing(&self, document: &Document, paragraph: Paragraph) -> Result<i32, DocumentError> {
        document.body_percent_line_spacing(body_paragraph(paragraph)).map_err(edit_error)
    }

    fn set_body_percent_line_spacing(
        &self, document: &mut Document, paragraph: Paragraph, percent: i32,
    ) -> Result<bool, DocumentError> {
        document.set_body_percent_line_spacing(body_paragraph(paragraph), percent)
            .map(|edit| edit.changed).map_err(edit_error)
    }

    fn paragraph_geometry(&self, document: &Document, paragraph: Paragraph) -> Result<ParagraphGeometry, DocumentError> {
        document.body_paragraph_geometry(body_paragraph(paragraph)).map(|geometry| ParagraphGeometry {
                margin_left: geometry.margin_left,
                margin_right: geometry.margin_right,
                indent: geometry.indent,
                spacing_before: geometry.spacing_before,
                spacing_after: geometry.spacing_after,
            }).map_err(edit_error)
    }

    fn set_paragraph_geometry(
        &self, document: &mut Document, paragraph: Paragraph, geometry: ParagraphGeometry,
    ) -> Result<bool, DocumentError> {
        document.set_body_paragraph_geometry(body_paragraph(paragraph), rhwp_wrap::ParagraphGeometry {
                margin_left: geometry.margin_left,
                margin_right: geometry.margin_right,
                indent: geometry.indent,
                spacing_before: geometry.spacing_before,
                spacing_after: geometry.spacing_after,
            })
            .map(|edit| edit.changed).map_err(edit_error)
    }

    fn paragraph_breaking(&self, document: &Document, paragraph: Paragraph) -> Result<ParagraphBreaking, DocumentError> {
        document.body_paragraph_breaking(body_paragraph(paragraph)).map(|breaking| ParagraphBreaking {
            korean_by_word: breaking.korean_by_word,
            english: breaking.english,
            minimum_space: breaking.minimum_space,
            grid: breaking.grid,
        }).map_err(edit_error)
    }

    fn set_paragraph_breaking(
        &self, document: &mut Document, paragraph: Paragraph, breaking: ParagraphBreaking,
    ) -> Result<bool, DocumentError> {
        document.set_body_paragraph_breaking(body_paragraph(paragraph), rhwp_wrap::ParagraphBreaking {
            korean_by_word: breaking.korean_by_word,
            english: breaking.english,
            minimum_space: breaking.minimum_space,
            grid: breaking.grid,
        }).map(|edit| edit.changed).map_err(edit_error)
    }

    fn paragraph_rtl(&self, document: &Document, paragraph: Paragraph) -> Result<bool, DocumentError> {
        document.body_paragraph_rtl(body_paragraph(paragraph)).map_err(edit_error)
    }

    fn set_paragraph_rtl(&self, document: &mut Document, paragraph: Paragraph, rtl: bool) -> Result<bool, DocumentError> {
        document.set_body_paragraph_rtl(body_paragraph(paragraph), rtl).map(|edit| edit.changed).map_err(edit_error)
    }

    fn paragraph_options(&self, document: &Document, paragraph: Paragraph) -> Result<ParagraphOptions, DocumentError> {
        document.body_paragraph_options(body_paragraph(paragraph)).map(|options| ParagraphOptions {
            kind: options.kind,
            level: options.level,
            widow_orphan: options.widow_orphan,
            keep_with_next: options.keep_with_next,
            keep_lines: options.keep_lines,
            page_break_before: options.page_break_before,
            vertical_align: options.vertical_align,
            font_line_height: options.font_line_height,
            single_line: options.single_line,
            auto_space_korean_english: options.auto_space_korean_english,
            auto_space_korean_number: options.auto_space_korean_number,
        }).map_err(edit_error)
    }

    fn set_paragraph_options(
        &self, document: &mut Document, paragraph: Paragraph, options: ParagraphOptions,
    ) -> Result<bool, DocumentError> {
        document.set_body_paragraph_options(body_paragraph(paragraph), rhwp_wrap::ParagraphOptions {
            kind: options.kind,
            level: options.level,
            widow_orphan: options.widow_orphan,
            keep_with_next: options.keep_with_next,
            keep_lines: options.keep_lines,
            page_break_before: options.page_break_before,
            vertical_align: options.vertical_align,
            font_line_height: options.font_line_height,
            single_line: options.single_line,
            auto_space_korean_english: options.auto_space_korean_english,
            auto_space_korean_number: options.auto_space_korean_number,
        }).map(|edit| edit.changed).map_err(edit_error)
    }

    fn cell_caret_rect(&self, document: &Document, at: CellTextPosition) -> Result<PageCaretRect, DocumentError> {
        let at = rhwp_wrap::CellTextPosition { paragraph: engine_cell(at.paragraph), byte: at.byte };
        document.cell_caret_rect(at).map(app_caret).map_err(cell_geometry_error)
    }

    fn hit_test_cell(
        &self,
        document: &Document,
        page_index: u32,
        x: f64,
        y: f64,
    ) -> Result<Option<CellTextPosition>, DocumentError> {
        let position = document.hit_test_cell(page_index, x, y).map_err(cell_geometry_error)?;
        Ok(position.map(|at| CellTextPosition { paragraph: app_cell(at.paragraph), byte: at.byte }))
    }

    fn comparison_source_table<'a>(&self, document: &'a Document, max_cells: usize) -> Option<crate::model::ComparisonSourceTable<'a>> {
        use crate::model::{ComparisonSourceCell, ComparisonSourceTable};

        let source = document.comparison_source_table(max_cells)?;
        Some(ComparisonSourceTable {
            address: app_table(source.address),
            dimensions: source.dimensions,
            cells: source.cells.into_iter().map(|cell| ComparisonSourceCell {
                start: cell.start,
                span: cell.span,
                paragraphs: cell.paragraphs,
            }).collect(),
        })
    }

    fn source_locations<'a>(&self, document: &'a Document) -> impl Iterator<Item = DocumentSourceLocation> + 'a {
        document.source_locations().map(app_source_location)
    }

    fn source_text<'a>(&self, document: &'a Document, location: DocumentSourceLocation) -> Result<&'a str, DocumentError> {
        let location = match location {
            DocumentSourceLocation::Body(paragraph) => rhwp_wrap::DocumentSourceLocation::Body(body_paragraph(paragraph)),
            DocumentSourceLocation::Cell(cell) => rhwp_wrap::DocumentSourceLocation::Cell(engine_cell(cell)),
        };
        document.source_text(location).map_err(|error| match error {
            rhwp_wrap::SourceReadError::NotFound => DocumentError::InvalidRange,
            rhwp_wrap::SourceReadError::UnsupportedContent => DocumentError::Unsupported,
        })
    }

    fn page_hide_target(&self, doc: &Document, page: u32) -> Result<PageHideTarget, DocumentError> {
        doc.page_hide_target(page).map(PageHideTarget).map_err(edit_error)
    }

    fn set_page_hide_flags(&self, doc: &mut Document, page: u32, target: &PageHideTarget,
        flags: crate::PageHideFlags) -> Result<bool, DocumentError> {
        let crate::PageHideFlags { header, footer, master_page, border, fill, page_number } = flags;
        let flags = rhwp_wrap::PageHideFlags { header, footer, master_page, border, fill, page_number };
        doc.set_page_hide_flags(page, &target.0, flags).map_err(edit_error)
    }

    fn preview_body_page_removal(&self, document: &Document, page: u32) -> Result<BodyPageRemovalTarget, DocumentError> {
        document.preview_body_page_removal(page).map(BodyPageRemovalTarget).map_err(edit_error)
    }
    fn remove_body_page(&self, document: &mut Document, page: u32, plan: &BodyPageRemovalTarget) -> Result<TextPosition, DocumentError> {
        returned_caret(document.remove_body_page(page, &plan.0).map_err(edit_error)?)
    }

    fn can_remove_empty_section(&self, document: &Document, at: TextPosition) -> bool {
        document.can_remove_empty_section(rhwp_wrap::TextPosition { paragraph: body_paragraph(at.paragraph), byte: at.byte })
    }

    fn remove_empty_section(&self, document: &mut Document, at: TextPosition) -> Result<TextPosition, DocumentError> {
        let at = rhwp_wrap::TextPosition { paragraph: body_paragraph(at.paragraph), byte: at.byte };
        returned_caret(document.remove_empty_section(at).map_err(edit_error)?)
    }

    fn merge_section_boundary(&self, document: &mut Document, right_section: usize) -> Result<TextPosition, DocumentError> {
        returned_caret(document.merge_section_boundary(right_section).map_err(edit_error)?)
    }

    fn can_delete_table_strip(&self, document: &Document, cell: CellParagraph, by_row: bool) -> bool {
        document.can_delete_table_strip(engine_table(cell.table), if by_row { cell.row } else { cell.column }, by_row)
    }

    fn delete_table_strip(&self, document: &mut Document, cell: CellParagraph, by_row: bool) -> Result<TableDimensions, DocumentError> {
        document.delete_table_strip(engine_table(cell.table), if by_row { cell.row } else { cell.column }, by_row)
            .map(|(rows, columns)| TableDimensions { rows, columns }).map_err(edit_error)
    }

    fn delete_empty_table_row(
        &self, document: &mut Document, table: TableAddress, row: u16,
    ) -> Result<TableDimensions, DocumentError> {
        document.delete_empty_table_row(engine_table(table), row)
            .map(|(rows, columns)| TableDimensions { rows, columns }).map_err(edit_error)
    }

    fn delete_repeated_first_body_row(
        &self, document: &mut Document, table: TableAddress, row: u16,
    ) -> Result<TableDimensions, DocumentError> {
        document.delete_repeated_first_body_row(engine_table(table), row)
            .map(|(rows, columns)| TableDimensions { rows, columns }).map_err(edit_error)
    }

    fn delete_empty_first_title_row(
        &self, document: &mut Document, table: TableAddress, row: u16,
    ) -> Result<TableDimensions, DocumentError> {
        document.delete_empty_first_title_row(engine_table(table), row)
            .map(|(rows, columns)| TableDimensions { rows, columns }).map_err(edit_error)
    }

    fn delete_empty_last_title_row(
        &self, document: &mut Document, table: TableAddress, row: u16,
    ) -> Result<TableDimensions, DocumentError> {
        document.delete_empty_last_title_row(engine_table(table), row)
            .map(|(rows, columns)| TableDimensions { rows, columns }).map_err(edit_error)
    }

    fn delete_empty_table_column(
        &self, document: &mut Document, table: TableAddress, column: u16,
    ) -> Result<TableDimensions, DocumentError> {
        document.delete_empty_table_column(engine_table(table), column)
            .map(|(rows, columns)| TableDimensions { rows, columns }).map_err(edit_error)
    }

    fn edit_merged_table_grid(
        &self, document: &mut Document, table: TableAddress, edit: crate::model::MergedTableEdit,
    ) -> Result<TableDimensions, DocumentError> {
        use crate::model::MergedTableEdit;
        use rhwp_wrap::SpanGridEdit;
        let edit = match edit {
            MergedTableEdit::InsertRow { index } => SpanGridEdit::InsertRow { index },
            MergedTableEdit::DeleteRow { row, empty_only } => SpanGridEdit::DeleteRow { row, empty_only },
            MergedTableEdit::InsertColumn { index } => SpanGridEdit::InsertColumn { index },
            MergedTableEdit::DeleteColumn { column, empty_only } => SpanGridEdit::DeleteColumn { column, empty_only },
        };
        document.edit_span_grid(engine_table(table), edit)
            .map(|(rows, columns)| TableDimensions { rows, columns }).map_err(edit_error)
    }

    fn can_join_table_with_next(&self, document: &Document, front: TableAddress, rear: TableAddress) -> bool {
        document.can_join_table_with_next(engine_table(front), engine_table(rear))
    }

    fn join_table_with_next(&self, document: &mut Document, front: TableAddress, rear: TableAddress) -> Result<(), DocumentError> {
        document.join_table_with_next(engine_table(front), engine_table(rear)).map_err(edit_error)
    }

    fn split_table_at_row(&self, document: &mut Document, table: TableAddress, row: u16) -> Result<TableAddress, DocumentError> {
        document.split_table_at_row(engine_table(table), row).map(app_table).map_err(edit_error)
    }

    fn split_nested_table_at_row(
        &self, document: &mut Document, holder: CellParagraph, control: usize, row: u16,
    ) -> Result<CellParagraph, DocumentError> {
        let address = rhwp_wrap::NestedTableAddress { parent: engine_cell(holder), control };
        document.split_nested_table_at_row(address, row).map(|address| app_cell(address.parent)).map_err(edit_error)
    }

    fn split_table_in_nested_cell(
        &self, document: &mut Document, holder: &crate::NestedCellAddress, control: usize, row: u16,
    ) -> Result<crate::NestedCellAddress, DocumentError> {
        let rear = document.split_table_in_nested_cell(&engine_nested_cell(holder), control, row).map_err(edit_error)?;
        let path = rear.path.iter().map(|step| crate::CellPathStep {
            control: step.control, row: step.row, column: step.column, paragraph: step.paragraph,
        }).collect();
        Ok(crate::NestedCellAddress { anchor: app_paragraph(rear.anchor), path })
    }

    fn insert_table_row(&self, document: &mut Document, table: TableAddress, row: u16) -> Result<TableDimensions, DocumentError> {
        table_row_dimensions(document.insert_table_row(engine_table(table), row))
    }

    fn insert_repeated_first_body_row(&self, document: &mut Document, table: TableAddress, row: u16) -> Result<TableDimensions, DocumentError> {
        table_row_dimensions(document.insert_repeated_first_body_row(engine_table(table), row))
    }

    fn insert_first_repeated_title_row(&self, document: &mut Document, table: TableAddress) -> Result<TableDimensions, DocumentError> {
        table_row_dimensions(document.insert_first_repeated_title_row(engine_table(table)))
    }

    fn insert_last_repeated_title_row(&self, document: &mut Document, table: TableAddress) -> Result<(u16, TableDimensions), DocumentError> {
        document.insert_last_repeated_title_row(engine_table(table)).map(|row| (row.inserted_row, TableDimensions { rows: row.rows, columns: row.columns })).map_err(table_structure_error)
    }

    fn insert_before_last_repeated_title_row(&self, document: &mut Document, table: TableAddress, row: u16) -> Result<TableDimensions, DocumentError> {
        table_row_dimensions(document.insert_before_last_repeated_title_row(engine_table(table), row))
    }

    fn insert_simple_table_row(&self, document: &mut Document, table: TableAddress, row: u16) -> Result<TableDimensions, DocumentError> {
        table_row_dimensions(document.insert_simple_table_row(engine_table(table), row))
    }

    fn preview_table_formulas(
        &self, document: &Document, request: crate::model::TableFormulaFill<'_>,
    ) -> Result<Vec<String>, DocumentError> {
        document.preview_table_formulas(engine_cell(request.first), request.through, request.template)
            .map_err(table_calculation_error)
    }

    fn fill_table_formulas(
        &self, document: &mut Document, request: crate::model::TableFormulaFill<'_>,
    ) -> Result<(), DocumentError> {
        let precision = engine_table_precision(request.precision);
        let format = rhwp_wrap::TableNumberFormat { precision, group_thousands: request.group_thousands };
        document.fill_table_formulas(engine_cell(request.first), request.through, request.template, format)
            .map(|_| ()).map_err(table_calculation_error)
    }

    fn insert_table_formula_at(
        &self, document: &mut Document, at: crate::CellTextPosition, formula: &str, value: &str,
        precision: crate::model::TablePrecision, group_thousands: bool,
    ) -> Result<(), DocumentError> {
        let format = rhwp_wrap::TableNumberFormat { precision: engine_table_precision(precision), group_thousands };
        let at = rhwp_wrap::CellTextPosition { paragraph: engine_cell(at.paragraph), byte: at.byte };
        document.insert_table_formula_at(at, formula, value, format).map_err(edit_error)
    }

    fn cell_formula(&self, document: &Document, at: CellParagraph) -> Option<crate::model::CellFormula> {
        document.cell_formula(engine_cell(at)).map(|found| crate::model::CellFormula { formula: found.formula, format: found.format, value: found.value })
    }

    fn set_cell_formula(&self, document: &mut Document, at: crate::CellTextPosition, formula: &str, format: &str) -> Result<(), DocumentError> {
        let at = rhwp_wrap::CellTextPosition { paragraph: engine_cell(at.paragraph), byte: at.byte };
        document.set_cell_formula(at, formula, format).map(|_| ()).map_err(edit_error)
    }

    fn insert_table_in_cell(
        &self, document: &mut Document, at: crate::CellTextPosition, rows: u16, columns: u16,
    ) -> Result<CellParagraph, DocumentError> {
        let at = rhwp_wrap::CellTextPosition { paragraph: engine_cell(at.paragraph), byte: at.byte };
        document.insert_table_in_cell(at, rows, columns).map(|address| app_cell(address.parent)).map_err(edit_error)
    }

    fn preview_table_calculation(
        &self, document: &Document, target: CellParagraph, formula: &str,
        precision: crate::model::TablePrecision, group_thousands: bool,
    ) -> Result<String, DocumentError> {
        let format = rhwp_wrap::TableNumberFormat { precision: engine_table_precision(precision), group_thousands };
        document.preview_table_calculation(engine_cell(target), formula, format).map_err(table_calculation_error)
    }

    fn preview_table_formula_values(
        &self, document: &Document, request: crate::model::TableFormulaFill<'_>,
    ) -> Result<Vec<String>, DocumentError> {
        let format = rhwp_wrap::TableNumberFormat {
            precision: engine_table_precision(request.precision), group_thousands: request.group_thousands,
        };
        document.preview_table_formula_values(engine_cell(request.first), request.through, request.template, format)
            .map_err(table_calculation_error)
    }

    fn preview_table_dates(
        &self, document: &Document, seed: CellParagraph, through: (u16, u16), step: crate::model::TableDateStep,
    ) -> Result<Vec<String>, DocumentError> {
        document.preview_table_dates(engine_cell(seed), through, engine_table_date_step(step)).map_err(table_date_error)
    }

    fn preview_table_dates_two_rows(
        &self, document: &Document, top_left: CellParagraph, step: crate::model::TableDateStep,
    ) -> Result<[String; 2], DocumentError> {
        document.preview_table_dates_two_rows(engine_cell(top_left), engine_table_date_step(step)).map_err(table_date_error)
    }

    fn preview_table_date_grid(
        &self, document: &Document, top_left: CellParagraph, bottom_right: (u16, u16),
        step: crate::model::TableDateStep,
    ) -> Result<Vec<String>, DocumentError> {
        document.preview_table_date_grid(engine_cell(top_left), bottom_right, engine_table_date_step(step))
            .map_err(table_date_error)
    }

    fn preview_table_integers(
        &self, document: &Document, first: CellParagraph, through: (u16, u16),
    ) -> Result<Vec<String>, DocumentError> {
        document.preview_table_integers(engine_cell(first), through).map_err(edit_error)
    }

    fn preview_nested_table_fill(
        &self, document: &Document, first: &crate::NestedCellAddress, through: (u16, u16), fill: crate::model::NestedTableFill,
    ) -> Result<Vec<String>, DocumentError> {
        document.preview_nested_table_fill(&engine_nested_cell(first), through, engine_nested_fill(fill))
            .map_err(table_date_error)
    }

    fn preview_table_copies(
        &self, document: &Document, first: CellParagraph, through: (u16, u16),
    ) -> Result<Vec<String>, DocumentError> {
        document.preview_table_copies(engine_cell(first), through).map_err(edit_error)
    }

    fn fill_table_integers(
        &self, document: &mut Document, first: CellParagraph, through: (u16, u16),
    ) -> Result<usize, DocumentError> {
        document.fill_table_integers(engine_cell(first), through).map_err(edit_error)
    }

    fn edit_table_values(
        &self, document: &mut Document, edit: crate::model::TableValueEdit<'_>,
    ) -> Result<(crate::model::TableValueOutcome, bool), DocumentError> {
        use crate::model::{TableValueEdit, TableValueOutcome};
        match edit {
            TableValueEdit::Calculate { target, formula, precision, group_thousands } => {
                let target = engine_cell(target);
                let before = document.cell_paragraph_text(target).ok().map(str::to_owned);
                let precision = engine_table_precision(precision);
                let format = rhwp_wrap::TableNumberFormat { precision, group_thousands };
                let result = document.calculate_table_cell(target, formula, format).map_err(table_calculation_error)?;
                let changed = before.as_deref() != Some(result.as_str());
                Ok((TableValueOutcome::Calculated(result), changed))
            }
            TableValueEdit::FillFormulaValues { request, approved } => {
                let format = rhwp_wrap::TableNumberFormat {
                    precision: engine_table_precision(request.precision), group_thousands: request.group_thousands,
                };
                let changed = document.fill_table_formula_values(engine_cell(request.first), request.through,
                    request.template, format, approved).map_err(table_calculation_error)?;
                Ok((TableValueOutcome::FormulaValuesFilled(changed), changed != 0))
            }
            TableValueEdit::FillDates { seed, through, step } => {
                let changed = document.fill_table_dates(engine_cell(seed), through, engine_table_date_step(step))
                    .map_err(table_date_error)?;
                Ok((TableValueOutcome::DatesFilled(changed), changed != 0))
            }
            TableValueEdit::FillDatesTwoRows { top_left, step } => {
                let changed = document.fill_table_dates_two_rows(engine_cell(top_left), engine_table_date_step(step))
                    .map_err(table_date_error)?;
                Ok((TableValueOutcome::DatesFilled(changed), changed != 0))
            }
            TableValueEdit::FillDateGrid { top_left, bottom_right, step } => {
                let changed = document.fill_table_date_grid(engine_cell(top_left), bottom_right, engine_table_date_step(step))
                    .map_err(table_date_error)?;
                Ok((TableValueOutcome::DatesFilled(changed), changed != 0))
            }
            TableValueEdit::FillCopies { first, through } => {
                let changed = document.fill_table_copies(engine_cell(first), through).map_err(edit_error)?;
                Ok((TableValueOutcome::CopiesFilled(changed), changed != 0))
            }
            TableValueEdit::FillNested { first, through, fill } => {
                let changed = document.fill_nested_table(&engine_nested_cell(first), through, engine_nested_fill(fill))
                    .map_err(table_date_error)?;
                Ok((TableValueOutcome::NestedFilled(changed), changed != 0))
            }
            TableValueEdit::ThousandsSeparators { table, rows, columns, insert } => {
                let change = if insert { rhwp_wrap::ThousandsSeparators::Insert } else { rhwp_wrap::ThousandsSeparators::Remove };
                let changed = document.change_table_thousands_separators(engine_table(table), rows, columns, change)
                    .map_err(edit_error)?;
                Ok((TableValueOutcome::SeparatorsChanged(changed), changed != 0))
            }
        }
    }

    fn table_outer_margin(&self, document: &Document, table: TableAddress) -> Result<[i16; 4], DocumentError> {
        document.table_outer_margin(engine_table(table)).map_err(edit_error)
    }

    fn set_table_outer_margin(&self, document: &mut Document, table: TableAddress, padding: [i16; 4]) -> Result<(), DocumentError> {
        document.set_table_outer_margin(engine_table(table), padding).map_err(edit_error)
    }

    fn table_default_padding(&self, document: &Document, table: TableAddress) -> Result<[i16; 4], DocumentError> {
        document.table_default_padding(engine_table(table)).map_err(edit_error)
    }

    fn set_table_default_padding(&self, document: &mut Document, table: TableAddress, padding: [i16; 4]) -> Result<(), DocumentError> {
        document.set_table_default_padding(engine_table(table), padding).map_err(edit_error)
    }

    fn cell_character_format(&self, document: &Document, cell: CellParagraph, property: crate::CellCharacterFormat) -> Result<crate::CellCharacterFormat, DocumentError> {
        let value = match property {
            crate::CellCharacterFormat::Bold(value) => rhwp_wrap::CellCharacterFormat::Bold(value),
            crate::CellCharacterFormat::FontSize(value) => rhwp_wrap::CellCharacterFormat::FontSize(value),
            crate::CellCharacterFormat::TextColor(value) => rhwp_wrap::CellCharacterFormat::TextColor(value),
        };
        document.cell_character_format(engine_cell(cell), value).map(|value| match value {
            rhwp_wrap::CellCharacterFormat::Bold(value) => crate::CellCharacterFormat::Bold(value),
            rhwp_wrap::CellCharacterFormat::FontSize(value) => crate::CellCharacterFormat::FontSize(value),
            rhwp_wrap::CellCharacterFormat::TextColor(value) => crate::CellCharacterFormat::TextColor(value),
        }).map_err(edit_error)
    }

    fn set_cell_character_format(&self, document: &mut Document, cell: CellParagraph, value: crate::CellCharacterFormat) -> Result<bool, DocumentError> {
        let value = match value {
            crate::CellCharacterFormat::Bold(value) => rhwp_wrap::CellCharacterFormat::Bold(value),
            crate::CellCharacterFormat::FontSize(value) => rhwp_wrap::CellCharacterFormat::FontSize(value),
            crate::CellCharacterFormat::TextColor(value) => rhwp_wrap::CellCharacterFormat::TextColor(value),
        };
        document.set_cell_character_format(engine_cell(cell), value).map_err(edit_error)
    }

    fn cell_bold(&self, document: &Document, cell: CellParagraph) -> Result<bool, DocumentError> {
        document.cell_bold(engine_cell(cell)).map_err(edit_error)
    }

    fn set_cell_bold(&self, document: &mut Document, cell: CellParagraph, bold: bool) -> Result<bool, DocumentError> {
        document.set_cell_bold(engine_cell(cell), bold).map_err(edit_error)
    }

    fn cell_centered(&self, document: &Document, cell: CellParagraph) -> Result<bool, DocumentError> {
        document.cell_centered(engine_cell(cell)).map_err(edit_error)
    }

    fn center_cell_paragraph(&self, document: &mut Document, cell: CellParagraph) -> Result<bool, DocumentError> {
        document.center_cell_paragraph(engine_cell(cell)).map_err(edit_error)
    }

    fn cell_fill(&self, document: &Document, cell: CellParagraph) -> Result<Option<[u8; 3]>, DocumentError> {
        document.cell_fill(engine_cell(cell)).map_err(edit_error)
    }

    fn make_label_table(&self, document: &mut Document, table: TableAddress, label: Option<[i32; 11]>) -> Result<bool, DocumentError> {
        document.make_label_table(engine_table(table), label).map_err(edit_error)
    }

    fn set_table_look(&self, document: &mut Document, table: TableAddress, look: [Option<[u8; 3]>; 4]) -> Result<bool, DocumentError> {
        document.set_table_look(engine_table(table), look).map_err(edit_error)
    }

    fn table_fill(&self, document: &Document, table: TableAddress) -> Result<Option<[u8; 3]>, DocumentError> {
        document.table_fill(engine_table(table)).map_err(edit_error)
    }

    fn table_placement(&self, document: &Document, table: TableAddress) -> Result<(bool, u8), DocumentError> {
        document.table_placement(engine_table(table)).map(|placed| (placed.treat_as_char, placed.wrap)).map_err(edit_error)
    }

    fn set_table_placement(&self, document: &mut Document, table: TableAddress, (treat_as_char, wrap): (bool, u8)) -> Result<bool, DocumentError> {
        document.set_table_placement(engine_table(table), rhwp_wrap::TablePlacementState { treat_as_char, wrap }).map_err(edit_error)
    }

    fn flip_table(&self, document: &mut Document, table: TableAddress, flip: u8) -> Result<bool, DocumentError> {
        use rhwp_wrap::TableFlip::{Columns, Rows, Transpose, TurnHalf, TurnLeft, TurnRight};
        let flip = [Rows, Columns, Transpose, TurnLeft, TurnHalf, TurnRight].get(usize::from(flip)).copied().ok_or(DocumentError::InvalidRange)?;
        document.flip_table(engine_table(table), flip).map_err(edit_error)
    }

    fn table_grid(&self, document: &Document, path: &crate::view_preferences::CellTablePath) -> Result<crate::table_ops::TableGrid, DocumentError> {
        table_ops::grid(document, path)
    }

    fn table_sort_rows(&self, document: &Document, path: &crate::view_preferences::CellTablePath, first: (u16, u16), last: (u16, u16)) -> Result<Vec<Vec<String>>, DocumentError> {
        table_ops::sort_rows(document, path, first, last)
    }

    fn apply_table_op(&self, document: &mut Document, path: &crate::view_preferences::CellTablePath, op: &crate::table_ops::TableOp) -> Result<crate::table_ops::TableOpOutcome, DocumentError> {
        table_ops::apply(document, path, op)
    }

    fn insert_drawn_table(&self, document: &mut Document, at: Paragraph, offset: (i32, i32), size: (u32, u32)) -> Result<TableAddress, DocumentError> {
        document.insert_drawn_table(body_paragraph(at), offset, (rhwp_wrap::PageLength(size.0), rhwp_wrap::PageLength(size.1)))
            .map(app_table).map_err(edit_error)
    }

    fn move_table_to_edge(&self, document: &mut Document, table: TableAddress, front: bool) -> Result<bool, DocumentError> {
        document.move_table_to_edge(engine_table(table), front).map_err(edit_error)
    }

    fn table_cell_spacing(&self, document: &Document, table: TableAddress) -> Result<i16, DocumentError> {
        document.table_cell_spacing(engine_table(table)).map_err(edit_error)
    }

    fn table_size(&self, document: &Document, table: TableAddress) -> Result<(PageLength, PageLength), DocumentError> {
        document.table_size(engine_table(table)).map(|(width, height)| (PageLength(width.0), PageLength(height.0))).map_err(edit_error)
    }

    fn table_description(&self, document: &Document, table: TableAddress) -> Result<String, DocumentError> {
        document.table_description(engine_table(table)).map_err(edit_error)
    }

    fn set_table_description(&self, document: &mut Document, table: TableAddress, text: &str) -> Result<bool, DocumentError> {
        document.set_table_description(engine_table(table), text).map_err(edit_error)
    }

    fn table_position(&self, document: &Document, table: TableAddress) -> Result<crate::TablePosition, DocumentError> {
        let at = document.table_position(engine_table(table)).map_err(edit_error)?;
        Ok(crate::TablePosition {
            horz_relative: at.horz_relative, horz_align: at.horz_align, horz_offset: at.horz_offset,
            vert_relative: at.vert_relative, vert_align: at.vert_align, vert_offset: at.vert_offset,
            restrict_in_page: at.restrict_in_page, allow_overlap: at.allow_overlap, text_flow: at.text_flow, keep_with_anchor: at.keep_with_anchor,
        })
    }

    fn set_table_position(&self, document: &mut Document, table: TableAddress, at: crate::TablePosition) -> Result<bool, DocumentError> {
        document.set_table_position(engine_table(table), rhwp_wrap::TablePosition {
            horz_relative: at.horz_relative, horz_align: at.horz_align, horz_offset: at.horz_offset,
            vert_relative: at.vert_relative, vert_align: at.vert_align, vert_offset: at.vert_offset,
            restrict_in_page: at.restrict_in_page, allow_overlap: at.allow_overlap, text_flow: at.text_flow, keep_with_anchor: at.keep_with_anchor,
        }).map_err(edit_error)
    }

    fn table_protection(&self, document: &Document, table: TableAddress) -> Result<(bool, bool), DocumentError> {
        document.table_protection(engine_table(table)).map_err(edit_error)
    }

    fn set_table_protection(&self, document: &mut Document, table: TableAddress, protection: (bool, bool)) -> Result<bool, DocumentError> {
        document.set_table_protection(engine_table(table), protection).map_err(edit_error)
    }

    fn set_table_size(&self, document: &mut Document, table: TableAddress, (width, height): (PageLength, PageLength)) -> Result<bool, DocumentError> {
        document.set_table_size(engine_table(table), (rhwp_wrap::PageLength(width.0), rhwp_wrap::PageLength(height.0))).map_err(edit_error)
    }

    fn set_table_cell_spacing(&self, document: &mut Document, table: TableAddress, spacing: i16) -> Result<bool, DocumentError> {
        document.set_table_cell_spacing(engine_table(table), spacing).map_err(edit_error)
    }

    fn set_table_fill(&self, document: &mut Document, table: TableAddress, color: Option<[u8; 3]>) -> Result<bool, DocumentError> {
        document.set_table_fill(engine_table(table), color).map_err(edit_error)
    }

    fn set_cell_fill(&self, document: &mut Document, cell: CellParagraph, color: Option<[u8; 3]>) -> Result<bool, DocumentError> {
        document.set_cell_fill(engine_cell(cell), color).map_err(edit_error)
    }

    fn cell_vertical_alignment(&self, document: &Document, cell: CellParagraph) -> Result<crate::CellVerticalAlignment, DocumentError> {
        use rhwp_wrap::CellVerticalAlignment as Engine;
        use crate::CellVerticalAlignment as App;
        document.cell_vertical_alignment(engine_cell(cell)).map(|value| match value {
            Engine::Top => App::Top,
            Engine::Center => App::Center,
            Engine::Bottom => App::Bottom,
        }).map_err(edit_error)
    }

    fn set_cell_vertical_alignment(&self, document: &mut Document, cell: CellParagraph, alignment: crate::CellVerticalAlignment) -> Result<bool, DocumentError> {
        use rhwp_wrap::CellVerticalAlignment as Engine;
        use crate::CellVerticalAlignment as App;
        let value = match alignment {
            App::Top => Engine::Top,
            App::Center => Engine::Center,
            App::Bottom => Engine::Bottom,
        };
        document.set_cell_vertical_alignment(engine_cell(cell), value).map_err(edit_error)
    }

    fn cell_alignment(&self, document: &Document, cell: CellParagraph) -> Result<ParagraphAlignment, DocumentError> {
        document.cell_alignment(engine_cell(cell)).map(app_paragraph_alignment).map_err(edit_error)
    }

    fn set_cell_alignment(&self, document: &mut Document, cell: CellParagraph, alignment: ParagraphAlignment) -> Result<bool, DocumentError> {
        document.set_cell_alignment(engine_cell(cell), engine_paragraph_alignment(alignment)).map_err(edit_error)
    }

    fn cell_paragraph_geometry(&self, document: &Document, cell: CellParagraph) -> Result<ParagraphGeometry, DocumentError> {
        document.cell_paragraph_geometry(engine_cell(cell)).map(|geometry| ParagraphGeometry {
            margin_left: geometry.margin_left, margin_right: geometry.margin_right, indent: geometry.indent,
            spacing_before: geometry.spacing_before, spacing_after: geometry.spacing_after,
        }).map_err(edit_error)
    }

    fn set_cell_paragraph_margins(&self, document: &mut Document, cell: CellParagraph, left: i32, right: i32) -> Result<bool, DocumentError> {
        document.set_cell_paragraph_margins(engine_cell(cell), left, right).map_err(edit_error)
    }

    fn set_cell_paragraph_indent(&self, document: &mut Document, cell: CellParagraph, indent: i32) -> Result<bool, DocumentError> {
        document.set_cell_paragraph_indent(engine_cell(cell), indent).map_err(edit_error)
    }

    fn adjust_adjacent_cell_paragraph_margins(
        &self, document: &mut Document, cells: [CellParagraph; 2], left_delta: i32, right_delta: i32,
    ) -> Result<bool, DocumentError> {
        document.adjust_adjacent_cell_paragraph_margins(cells.map(engine_cell), left_delta, right_delta).map_err(edit_error)
    }

    fn table_cell_padding(&self, document: &Document, cell: CellParagraph) -> Result<crate::CellPadding, DocumentError> {
        document.table_cell_padding(engine_table(cell.table), (cell.row, cell.column))
            .map(|padding| crate::CellPadding {
                stored: padding.stored, table_default: padding.table_default, custom: padding.custom,
            })
            .map_err(edit_error)
    }

    fn set_table_cell_padding(&self, document: &mut Document, cell: CellParagraph, padding: Option<[i16; 4]>) -> Result<(), DocumentError> {
        document.set_table_cell_padding(engine_table(cell.table), (cell.row, cell.column), padding).map_err(edit_error)
    }

    fn table_cell_size(
        &self, document: &Document, cell: CellParagraph,
    ) -> Result<(PageLength, PageLength), DocumentError> {
        document.table_cell_size(engine_table(cell.table), (cell.row, cell.column))
            .map(|(width, height)| (PageLength(width.0), PageLength(height.0))).map_err(edit_error)
    }

    fn equal_rows_pending(&self, doc: &Document, table: TableAddress, columns: u16, rows: (u16, u16)) -> Result<bool, DocumentError> {
        doc.equal_rows_pending(engine_table(table), columns, rows).map_err(edit_error)
    }

    fn equalize_rows(&self, doc: &mut Document, table: TableAddress, columns: u16, rows: (u16, u16)) -> Result<(), DocumentError> {
        doc.equalize_rows(engine_table(table), columns, rows).map_err(edit_error)
    }

    fn equal_columns_pending(&self, doc: &Document, table: TableAddress, rows: u16, columns: (u16, u16)) -> Result<bool, DocumentError> {
        doc.equal_columns_pending(engine_table(table), rows, columns).map_err(edit_error)
    }

    fn equalize_columns(&self, doc: &mut Document, table: TableAddress, rows: u16, columns: (u16, u16)) -> Result<(), DocumentError> {
        doc.equalize_columns(engine_table(table), rows, columns).map_err(edit_error)
    }

    fn set_table_cell_size(
        &self, document: &mut Document, cell: CellParagraph, size: (PageLength, PageLength),
    ) -> Result<(), DocumentError> {
        let (width, height) = size;
        document.set_table_cell_size(
            engine_table(cell.table), (cell.row, cell.column), (rhwp_wrap::PageLength(width.0), rhwp_wrap::PageLength(height.0)),
        ).map_err(edit_error)
    }

    fn table_pagination(&self, document: &Document, table: TableAddress) -> Result<crate::TablePagination, DocumentError> {
        document.table_pagination(engine_table(table))
            .map(|options| crate::TablePagination {
                page_break: app_table_page_break(options.page_break),
                header_rows: options.header_rows,
                repeat_header: options.repeat_header,
            })
            .map_err(table_structure_error)
    }

    fn set_table_pagination(&self, document: &mut Document, table: TableAddress, options: crate::TablePagination) -> Result<(), DocumentError> {
        document.set_table_pagination(engine_table(table), rhwp_wrap::TablePagination {
            page_break: engine_table_page_break(options.page_break),
            header_rows: options.header_rows,
            repeat_header: options.repeat_header,
        }).map_err(table_structure_error)
    }

    fn set_table_page_break(&self, document: &mut Document, table: TableAddress, page_break: crate::TablePageBreak) -> Result<(), DocumentError> {
        document.set_table_page_break(engine_table(table), engine_table_page_break(page_break)).map_err(table_structure_error)
    }

    fn can_edit_table_span(&self, document: &Document, table: TableAddress, edit: crate::model::TableSpanEdit) -> bool {
        use crate::model::TableSpanEdit;

        let (start, end) = match edit {
            TableSpanEdit::Merge { start, end } => (start, Some(end)),
            TableSpanEdit::Split { cell } => (cell, None),
        };
        document.can_edit_table_span(engine_table(table), start, end)
    }

    fn can_edit_nested_table_span(&self, document: &Document, path: &crate::view_preferences::CellTablePath, edit: crate::model::TableSpanEdit) -> bool {
        nested_span_request(path, edit).is_some_and(|(address, row, column, last)| {
            document.can_edit_nested_table_span(address, row, column, last)
        })
    }

    fn edit_nested_table_span(&self, document: &mut Document, path: &crate::view_preferences::CellTablePath, edit: crate::model::TableSpanEdit) -> Result<(), DocumentError> {
        let (address, row, column, last) = nested_span_request(path, edit).ok_or(DocumentError::InvalidRange)?;
        match last {
            Some(last) => document.merge_nested_table_cells(address, row, column, last),
            None => document.split_nested_table_cell(address, row, column),
        }.map_err(table_structure_error)
    }

    fn edit_table_span(
        &self, document: &mut Document, table: TableAddress, edit: crate::model::TableSpanEdit,
    ) -> Result<(), DocumentError> {
        use crate::model::TableSpanEdit;
        use rhwp_wrap::TableStructureError::*;

        let table = engine_table(table);
        match edit {
            TableSpanEdit::Merge { start, end } => document.merge_table_cells(table, start, end),
            TableSpanEdit::Split { cell } => document.split_table_cell(table, cell),
        }.map_err(|error| match error {
            TableNotFound | InvalidRowIndex => DocumentError::InvalidRange,
            UnsupportedContent => DocumentError::Unsupported,
            UpdateFailed | RecoveryFailed => DocumentError::EngineFailure,
        })
    }

    fn subdivide_body_cell(&self, document: &mut Document, cell: CellParagraph, rows: u16, columns: u16) -> Result<(), DocumentError> {
        if cell.paragraph != 0 {
            return Err(DocumentError::InvalidRange);
        }
        document.subdivide_body_cell(engine_table(cell.table), cell.row, cell.column, rows, columns).map_err(edit_error)
    }

    fn insert_table_column(
        &self,
        document: &mut Document,
        table: TableAddress,
        selected_column: u16,
        side: TableColumnSide,
    ) -> Result<(u16, TableDimensions), DocumentError> {
        use rhwp_wrap::TableColumnInsertionError::*;

        let side = match side {
            TableColumnSide::Left => rhwp_wrap::TableColumnSide::Left,
            TableColumnSide::Right => rhwp_wrap::TableColumnSide::Right,
        };
        let inserted = document.insert_table_column(engine_table(table), selected_column, side)
            .map_err(|error| match error {
                TableNotFound | InvalidColumnIndex => DocumentError::InvalidRange,
                UnsupportedContent => DocumentError::Unsupported,
                WouldChangeLayout => DocumentError::TableColumnWouldChangeLayout,
                UpdateFailed | RecoveryFailed => DocumentError::EngineFailure,
            })?;
        let dimensions = TableDimensions { rows: inserted.rows, columns: inserted.columns };
        Ok((inserted.inserted_column, dimensions))
    }

    fn page_number_placement(&self, document: &Document) -> Result<Option<crate::PageNumberPlacement>, DocumentError> {
        document.page_number_placement().map(|placement| placement.map(|value| crate::PageNumberPlacement {
            owner: app_paragraph(value.owner),
            location: crate::PageNumberLocation::from_code(value.location as u8).unwrap_or(crate::PageNumberLocation::BottomCenter),
        })).map_err(edit_error)
    }

    fn check_first_hwpx_page_number(&self, document: &Document, anchor: Paragraph) -> Result<(), DocumentError> {
        document.check_first_hwpx_page_number(body_paragraph(anchor)).map_err(edit_error)
    }

    fn set_page_number_placement(&self, document: &mut Document, anchor: Paragraph,
        previous: Option<crate::PageNumberPlacement>, position: crate::PageNumberLocation,
    ) -> Result<bool, DocumentError> {
        let location = |location| match location {
            crate::PageNumberLocation::TopLeft => rhwp_wrap::PageNumberLocation::TopLeft,
            crate::PageNumberLocation::TopCenter => rhwp_wrap::PageNumberLocation::TopCenter,
            crate::PageNumberLocation::TopRight => rhwp_wrap::PageNumberLocation::TopRight,
            crate::PageNumberLocation::BottomLeft => rhwp_wrap::PageNumberLocation::BottomLeft,
            crate::PageNumberLocation::BottomCenter => rhwp_wrap::PageNumberLocation::BottomCenter,
            crate::PageNumberLocation::BottomRight => rhwp_wrap::PageNumberLocation::BottomRight,
            crate::PageNumberLocation::OutsideTop => rhwp_wrap::PageNumberLocation::OutsideTop,
            crate::PageNumberLocation::OutsideBottom => rhwp_wrap::PageNumberLocation::OutsideBottom,
            crate::PageNumberLocation::InsideTop => rhwp_wrap::PageNumberLocation::InsideTop,
            crate::PageNumberLocation::InsideBottom => rhwp_wrap::PageNumberLocation::InsideBottom,
        };
        let previous = previous.map(|value| rhwp_wrap::PageNumberPlacement {
            owner: body_paragraph(value.owner),
            location: location(value.location),
        });
        let (target, wanted) = (body_paragraph(anchor), location(position));
        document.set_page_number_placement(target, previous, wanted).or_else(|error| {
            // An HWP document refuses the checked path; the general one puts the same plain number (12-25).
            document.set_any_page_number(target, wanted as u8, 0, true).map_err(|_| error)
        }).map_err(edit_error)
    }

    fn section_line_numbers(&self, document: &Document, section: usize) -> Result<crate::SectionLineNumbers, DocumentError> {
        let settings = document.section_line_numbers(section).map_err(page_setup_error)?;
        Ok(crate::SectionLineNumbers {
            enabled: settings.enabled,
            restart: match settings.restart {
                rhwp_wrap::LineNumberRestart::Page => crate::LineNumberRestart::Page,
                rhwp_wrap::LineNumberRestart::Section => crate::LineNumberRestart::Section,
                rhwp_wrap::LineNumberRestart::Continue => crate::LineNumberRestart::Continue,
            },
            start: settings.start,
            interval: settings.interval,
            distance: settings.distance,
        })
    }

    fn section_page_border_policy(&self, document: &Document, section: usize) -> Result<crate::SectionPageBorderPolicy, DocumentError> {
        let policy = document.section_page_border_policy(section).map_err(page_setup_error)?;
        let pages = match policy.pages {
            rhwp_wrap::PageBorderPages::All => crate::PageBorderPages::All,
            rhwp_wrap::PageBorderPages::FirstOnly => crate::PageBorderPages::FirstOnly,
            rhwp_wrap::PageBorderPages::ExceptFirst => crate::PageBorderPages::ExceptFirst,
        };
        let inclusion = |rhwp_wrap::PageBorderInclusion { header, footer }| crate::PageBorderInclusion { header, footer };
        Ok(crate::SectionPageBorderPolicy {
            pages, both: inclusion(policy.both), odd: inclusion(policy.odd), even: inclusion(policy.even),
        })
    }

    fn set_section_line_numbers(
        &self, document: &mut Document, section: usize, settings: crate::SectionLineNumbers,
    ) -> Result<bool, DocumentError> {
        let settings = rhwp_wrap::SectionLineNumbers {
            enabled: settings.enabled,
            restart: match settings.restart {
                crate::LineNumberRestart::Page => rhwp_wrap::LineNumberRestart::Page,
                crate::LineNumberRestart::Section => rhwp_wrap::LineNumberRestart::Section,
                crate::LineNumberRestart::Continue => rhwp_wrap::LineNumberRestart::Continue,
            },
            start: settings.start,
            interval: settings.interval,
            distance: settings.distance,
        };
        document.set_section_line_numbers(section, settings).map_err(page_setup_error)
    }

    fn set_section_page_border_policy(
        &self, document: &mut Document, section: usize, settings: crate::SectionPageBorderPolicy,
    ) -> Result<bool, DocumentError> {
        let pages = match settings.pages {
            crate::PageBorderPages::All => rhwp_wrap::PageBorderPages::All,
            crate::PageBorderPages::FirstOnly => rhwp_wrap::PageBorderPages::FirstOnly,
            crate::PageBorderPages::ExceptFirst => rhwp_wrap::PageBorderPages::ExceptFirst,
        };
        let inclusion = |crate::PageBorderInclusion { header, footer }| rhwp_wrap::PageBorderInclusion { header, footer };
        let policy = rhwp_wrap::SectionPageBorderPolicy {
            pages, both: inclusion(settings.both), odd: inclusion(settings.odd), even: inclusion(settings.even),
        };
        document.set_section_page_border_policy(section, policy).map_err(page_setup_error)
    }

    fn section_default_tab_spacing(&self, document: &Document, section: usize) -> Result<crate::PageLength, DocumentError> {
        document.section_default_tab_spacing(section).map(|spacing| crate::PageLength(spacing.0)).map_err(page_setup_error)
    }

    fn set_section_default_tab_spacing(
        &self, document: &mut Document, section: usize, spacing: crate::PageLength,
    ) -> Result<bool, DocumentError> {
        document.set_section_default_tab_spacing(section, rhwp_wrap::PageLength(spacing.0)).map_err(page_setup_error)
    }

    fn section_columns(&self, document: &Document, section: usize) -> Result<(u8, crate::PageLength), DocumentError> {
        document.section_columns(section).map(|(count, gap)| (count, crate::PageLength(gap.0))).map_err(page_setup_error)
    }

    fn outline_scheme(&self, document: &Document) -> Result<[(String, u8); 7], DocumentError> {
        document.outline_scheme().map_err(edit_error)
    }

    fn set_outline_scheme(&self, document: &mut Document, levels: &crate::text_format::OutlineScheme<'_>) -> Result<bool, DocumentError> {
        let scheme = rhwp_wrap::OutlineScheme { levels: levels.levels, auto_indent: levels.auto_indent, text_offsets: levels.text_offsets };
        document.set_outline_scheme(&scheme).map_err(edit_error)
    }

    fn section_column_separator(&self, document: &Document, section: usize) -> Result<Option<(u8, u8, u32)>, DocumentError> {
        document.section_column_separator(section).map_err(page_setup_error)
    }

    /// 어느 문서에서나 읽는 쪽 번호: (위치 1–10, 번호 모양 0–5, 줄표 넣기).
    fn section_page_number_anywhere(&self, document: &Document, _section: usize) -> Result<Option<(u8, u8, bool)>, DocumentError> {
        document.any_page_number().map_err(edit_error)
    }

    /// 어느 문서에서나 넣는 쪽 번호: (문단, 위치, 번호 모양, 줄표 넣기).
    fn set_section_page_number_anywhere(&self, document: &mut Document, section: usize, number: (usize, u8, u8, bool)) -> Result<bool, DocumentError> {
        if number.1 == 0 {
            // 위치 0은 쪽 번호 없음.
            return document.clear_any_page_number().map_err(edit_error);
        }
        let anchor = rhwp_wrap::BodyParagraph { section, paragraph: number.0 };
        document.set_any_page_number(anchor, number.1, number.2, number.3).map_err(edit_error)
    }

    /// 쪽 번호의 번호 모양 (0: 1, 1: ①, 2: I, 3: i, 4: A, 5: a) 과 줄표 넣기.
    fn section_page_number_style(&self, document: &Document, _section: usize) -> Result<Option<(u8, bool)>, DocumentError> {
        document.page_number_style().map_err(edit_error)
    }

    /// 단 방향: 0 왼쪽부터, 1 오른쪽부터, 2 맞쪽.
    fn section_column_direction(&self, document: &Document, section: usize) -> Result<u8, DocumentError> {
        document.section_column_direction(section).map_err(page_setup_error)
    }

    fn set_section_column_separator(&self, document: &mut Document, section: usize, line: Option<(u8, u8, u32)>) -> Result<bool, DocumentError> {
        document.set_section_column_separator(section, line).map_err(page_setup_error)
    }

    /// 쪽 번호의 번호 모양 (0: 1, 1: ①, 2: I, 3: i, 4: A, 5: a) 과 줄표 넣기.
    fn set_section_page_number_style(&self, document: &mut Document, _section: usize, style: Option<(u8, bool)>) -> Result<bool, DocumentError> {
        let (shape, dashes) = style.ok_or(DocumentError::Unsupported)?;
        document.set_page_number_style(shape, dashes).map_err(edit_error)
    }

    /// 단 방향: 0 왼쪽부터, 1 오른쪽부터, 2 맞쪽.
    fn set_section_column_direction(&self, document: &mut Document, section: usize, direction: u8) -> Result<bool, DocumentError> {
        document.set_section_column_direction(section, direction).map_err(page_setup_error)
    }

    /// 단 종류: 0 일반 단, 1 배분 단, 2 평행 단.
    fn section_column_kind(&self, document: &Document, section: usize) -> Result<u8, DocumentError> {
        document.section_column_kind(section).map_err(page_setup_error)
    }

    /// 단 종류: 0 일반 단, 1 배분 단, 2 평행 단.
    fn set_section_column_kind(&self, document: &mut Document, section: usize, kind: u8) -> Result<bool, DocumentError> {
        document.set_section_column_kind(section, kind).map_err(page_setup_error)
    }

    /// 단별 너비: each column's width and the gap after it, in HWPUNIT; the last gap is 0.
    fn section_column_widths(&self, document: &Document, section: usize) -> Result<Vec<(u32, u32)>, DocumentError> {
        let columns = document.section_column_widths(section).map_err(page_setup_error)?;
        Ok(columns.into_iter().map(|(width, gap)| (width.0, gap.0)).collect())
    }

    /// Gives two or more columns widths of their own (단 너비 동일하게 off).
    fn set_section_column_widths(&self, document: &mut Document, section: usize, columns: &[(u32, u32)]) -> Result<bool, DocumentError> {
        let columns: Vec<_> = columns.iter().map(|(width, gap)| (rhwp_wrap::PageLength(*width), rhwp_wrap::PageLength(*gap))).collect();
        document.set_section_column_widths(section, &columns).map_err(page_setup_error)
    }

    fn set_section_columns(
        &self, document: &mut Document, section: usize, count: u8, gap: crate::PageLength,
    ) -> Result<bool, DocumentError> {
        document.set_section_columns(section, count, rhwp_wrap::PageLength(gap.0)).map_err(page_setup_error)
    }

    fn section_master_line(&self, document: &Document, section: usize) -> Result<Option<String>, DocumentError> {
        let master = document.section_master_text(section).map_err(page_setup_error)?;
        if master.as_ref().is_some_and(|master| master.text.chars().any(char::is_control)) {
            return Err(DocumentError::Unsupported);
        }
        Ok(master.map(|master| master.text))
    }

    fn section_master_line_style(&self, document: &Document, section: usize) -> Result<crate::contracts::MasterLineStyle, DocumentError> {
        let master = document.section_master_text(section).map_err(page_setup_error)?
            .ok_or(DocumentError::Unsupported)?;
        Ok(crate::contracts::MasterLineStyle {
            x: master.x.0, y: master.y.0, font_size: master.font_size, color: master.color, bold: master.bold,
        })
    }

    fn set_section_master_line(
        &self, document: &mut Document, section: usize, text: Option<&str>,
    ) -> Result<bool, DocumentError> {
        let current = document.section_master_text(section).map_err(page_setup_error)?;
        if current.as_ref().is_some_and(|master| master.text.chars().any(char::is_control)) {
            return Err(DocumentError::Unsupported);
        }
        if text.is_some_and(|text| text.is_empty() || text.chars().any(char::is_control) || text.chars().count() > 4000) {
            return Err(DocumentError::InvalidRange);
        }
        let next = text.map(|text| rhwp_wrap::MasterPageText {
            text: text.to_owned(),
            ..current.unwrap_or_else(|| rhwp_wrap::MasterPageText {
                text: String::new(), x: rhwp_wrap::PageLength(1200), y: rhwp_wrap::PageLength(3000),
                font_size: 1000, color: [0; 3], bold: false,
            })
        });
        document.set_section_master_text(section, next.as_ref()).map_err(page_setup_error)
    }

    fn section_master_position(
        &self, document: &Document, section: usize,
    ) -> Result<crate::PageLength, DocumentError> {
        let master = read_positionable_master(document, section)?;
        Ok(crate::PageLength(master.x.0))
    }

    fn set_section_master_position(
        &self, document: &mut Document, section: usize, position: crate::PageLength,
    ) -> Result<bool, DocumentError> {
        let mut master = read_positionable_master(document, section)?;
        master.x = rhwp_wrap::PageLength(position.0);
        document.set_section_master_text(section, Some(&master)).map_err(page_setup_error)
    }

    fn set_section_png_background(
        &self, document: &mut Document, section: usize, bytes: &[u8], sha256: [u8; 32],
    ) -> Result<bool, DocumentError> {
        document.set_section_png_background(section, bytes, sha256).map_err(page_setup_error)
    }

    fn section_png_background_sha256(
        &self, document: &Document, section: usize,
    ) -> Result<Option<[u8; 32]>, DocumentError> {
        document.section_png_background_sha256(section).map_err(page_setup_error)
    }

    fn section_solid_background(&self, doc: &Document, section: usize) -> Result<Option<[u8; 3]>, DocumentError> {
        doc.section_solid_background(section).map_err(page_setup_error)
    }

    fn set_section_solid_background(&self, doc: &mut Document, section: usize, color: Option<[u8; 3]>) -> Result<bool, DocumentError> {
        doc.set_section_solid_background(section, color).map_err(page_setup_error)
    }

    fn section_parity_background(&self, doc: &Document, section: usize, parity: crate::BackgroundParity) -> Result<Option<[u8; 3]>, DocumentError> {
        doc.section_parity_background(section, engine_background_parity(parity)).map_err(page_setup_error)
    }

    fn section_page_gradient(&self, doc: &Document, section: usize, parity: Option<crate::BackgroundParity>) -> Result<Option<crate::PageGradient>, DocumentError> {
        doc.section_page_gradient(section, parity.map(engine_background_parity))
            .map(|gradient| gradient.map(|rhwp_wrap::PageGradient { start, end, angle }| crate::PageGradient { start, end, angle }))
            .map_err(page_setup_error)
    }

    fn set_section_parity_background(&self, doc: &mut Document, section: usize, parity: crate::BackgroundParity, color: Option<[u8; 3]>) -> Result<bool, DocumentError> {
        doc.set_section_parity_background(section, engine_background_parity(parity), color).map_err(page_setup_error)
    }

    fn set_section_page_gradient(&self, doc: &mut Document, section: usize, parity: Option<crate::BackgroundParity>, gradient: crate::PageGradient) -> Result<bool, DocumentError> {
        let crate::PageGradient { start, end, angle } = gradient;
        doc.set_section_page_gradient(section, parity.map(engine_background_parity), rhwp_wrap::PageGradient { start, end, angle })
            .map_err(page_setup_error)
    }

    fn replace_section_page_gradient(&self, doc: &mut Document, section: usize, parity: Option<crate::BackgroundParity>, color: Option<[u8; 3]>) -> Result<bool, DocumentError> {
        doc.replace_section_page_gradient(section, parity.map(engine_background_parity), color).map_err(page_setup_error)
    }

    fn section_page_binding(&self, document: &Document, section: usize) -> Result<crate::PageBinding, DocumentError> {
        document.section_page_binding(section).map(|binding| match binding {
            rhwp_wrap::PageBinding::OneSide => crate::PageBinding::OneSide,
            rhwp_wrap::PageBinding::Facing => crate::PageBinding::Facing,
            rhwp_wrap::PageBinding::Top => crate::PageBinding::Top,
        }).map_err(page_setup_error)
    }

    fn section_page_grid(&self, document: &Document, section: usize) -> Result<(i16, i16), DocumentError> {
        document.section_page_grid(section).map_err(page_setup_error)
    }

    fn set_section_range_page_grid(
        &self, document: &mut Document, sections: std::ops::Range<usize>, grid: (i16, i16),
    ) -> Result<bool, DocumentError> {
        document.set_section_range_page_grid(sections, grid).map_err(page_setup_error)
    }

    fn set_section_range_page_binding(
        &self, document: &mut Document, sections: std::ops::Range<usize>, binding: crate::PageBinding,
    ) -> Result<bool, DocumentError> {
        let binding = match binding {
            crate::PageBinding::OneSide => rhwp_wrap::PageBinding::OneSide,
            crate::PageBinding::Facing => rhwp_wrap::PageBinding::Facing,
            crate::PageBinding::Top => rhwp_wrap::PageBinding::Top,
        };
        document.set_section_range_page_binding(sections, binding).map_err(page_setup_error)
    }

    fn section_page_setup(&self, document: &Document, section: usize) -> Result<SectionPageSetup, DocumentError> {
        document.section_page_setup(section).map(app_page_setup).map_err(page_setup_error)
    }

    fn set_section_page_setup(
        &self,
        document: &mut Document,
        section: usize,
        setup: SectionPageSetup,
    ) -> Result<bool, DocumentError> {
        document.set_section_page_setup(section, engine_page_setup(setup)).map_err(page_setup_error)
    }

    fn set_all_section_page_setup(
        &self,
        document: &mut Document,
        setup: SectionPageSetup,
    ) -> Result<bool, DocumentError> {
        document.set_all_section_page_setup(engine_page_setup(setup)).map_err(page_setup_error)
    }

    fn set_section_range_page_setup(
        &self,
        document: &mut Document,
        sections: std::ops::Range<usize>, setup: SectionPageSetup,
    ) -> Result<bool, DocumentError> {
        document.set_section_range_page_setup(sections, engine_page_setup(setup)).map_err(page_setup_error)
    }

    fn create(&self) -> Result<Document, DocumentError> {
        rhwp_wrap::new_document(NewDocument::A4Portrait).map_err(|_| DocumentError::EngineFailure)
    }

    fn open(&self, bytes: &[u8]) -> Result<Document, DocumentError> {
        let mut document = rhwp_wrap::open_document(bytes).map_err(open_error)?;
        // As Hangul 2024 does when it opens a file, 날짜/시간 코드 show today; the document is
        // registered afterwards, so it still opens unchanged.
        if let Some(now) = local_moment() {
            document.refresh_date_codes(now);
        }
        Ok(document)
    }

    fn checkpoint(&self, document: &mut Document) -> Result<DocumentCheckpoint, DocumentError> {
        document.checkpoint().map_err(|_| DocumentError::EngineFailure)
    }

    fn restore(&self, document: &mut Document, checkpoint: &DocumentCheckpoint) -> Result<(), DocumentError> {
        document.restore_checkpoint(checkpoint).map_err(|_| DocumentError::EngineFailure)
    }

    fn paragraph<'a>(
        &self,
        document: &'a Document,
        paragraph: Paragraph,
    ) -> Result<&'a str, DocumentError> {
        document.paragraph_text(body_paragraph(paragraph)).map_err(read_error)
    }

    fn replace(
        &self,
        document: &mut Document,
        range: TextRange,
        replacement: &str,
    ) -> Result<(), DocumentError> {
        let range = rhwp_wrap::TextRange {
            paragraph: body_paragraph(range.paragraph),
            bytes: range.bytes,
        };
        document
            .apply(DocumentEdit::ReplaceText { range, replacement })
            .map(|_| ())
            .map_err(edit_error)
    }

    fn body_span_fragments(
        &self, document: &Document, page: u32, start: TextPosition, end: TextPosition,
    ) -> Result<Vec<crate::CellSearchFragment>, DocumentError> {
        let position = |at: TextPosition| rhwp_wrap::TextPosition { paragraph: body_paragraph(at.paragraph), byte: at.byte };
        let fragments = document.body_span_fragments(page, position(start), position(end)).map_err(edit_error)?;
        Ok(fragments.into_iter().map(app_search_fragment).collect())
    }

    fn replace_with_checkpoint(
        &self, document: &mut Document, range: TextRange, replacement: &str,
    ) -> Result<DocumentCheckpoint, DocumentError> {
        let range = rhwp_wrap::TextRange { paragraph: body_paragraph(range.paragraph), bytes: range.bytes };
        document.replace_body_text_recorded(range, replacement).map(|(_, checkpoint)| checkpoint).map_err(edit_error)
    }

    fn cell_search_fragments(
        &self, document: &Document, location: crate::CellSearchLocation<'_>, bytes: Range<usize>,
    ) -> Result<Vec<crate::CellSearchFragment>, DocumentError> {
        let fragments = match location {
            crate::CellSearchLocation::Direct(cell) => document.cell_search_fragments(&rhwp_wrap::CellTextRange {
                paragraph: engine_cell(cell), bytes,
            }),
            crate::CellSearchLocation::Nested(cell) => document.nested_cell_search_fragments(&rhwp_wrap::NestedCellRange {
                address: engine_nested_cell(cell), bytes,
            }),
        }.map_err(edit_error)?;
        Ok(fragments.into_iter().map(app_search_fragment).collect())
    }

    fn nested_cell_sources<'a>(
        &self, document: &'a Document,
    ) -> impl Iterator<Item = (crate::NestedCellAddress, &'a str)> + 'a {
        document.nested_cell_sources().map(|(address, text)| {
            let path = address.path.into_iter().map(|step| crate::CellPathStep {
                control: step.control, row: step.row, column: step.column, paragraph: step.paragraph,
            }).collect();
            (crate::NestedCellAddress { anchor: app_paragraph(address.anchor), path }, text)
        })
    }

    fn nested_cell_text<'a>(
        &self, document: &'a Document, address: &crate::NestedCellAddress,
    ) -> Result<&'a str, DocumentError> {
        document.nested_cell_text(&engine_nested_cell(address)).map_err(edit_error)
    }

    fn read_nested_table_caption<'a>(
        &self, document: &'a Document, page: u32, address: &crate::NestedCellAddress,
    ) -> Result<&'a str, DocumentError> {
        document.read_nested_table_caption(page, &engine_nested_cell(address)).map_err(edit_error)
    }

    fn read_nested_top_caption_for_end_edit<'a>(
        &self, document: &'a Document, page: u32, address: &crate::NestedCellAddress,
    ) -> Result<&'a str, DocumentError> {
        document.read_nested_top_caption_for_end_edit(page, &engine_nested_cell(address)).map_err(edit_error)
    }

    fn change_nested_top_caption_end(
        &self, document: &mut Document, page: u32, address: &crate::NestedCellAddress,
        source: &str, replacement: &str,
    ) -> Result<bool, DocumentError> {
        document.change_nested_top_caption_end(page, &engine_nested_cell(address), source, replacement).map_err(edit_error)
    }

    fn change_nested_bottom_caption_end(
        &self, document: &mut Document, page: u32, address: &crate::NestedCellAddress,
        source: &str, replacement: &str,
    ) -> Result<bool, DocumentError> {
        document.change_nested_bottom_caption_end(page, &engine_nested_cell(address), source, replacement).map_err(edit_error)
    }

    fn change_nested_top_caption_hangul_end(
        &self, document: &mut Document, page: u32, address: &crate::NestedCellAddress,
        source: &str, replacement: &str,
    ) -> Result<bool, DocumentError> {
        document.change_nested_top_caption_hangul_end(page, &engine_nested_cell(address), source, replacement).map_err(edit_error)
    }

    fn nested_bottom_caption_evidence(
        &self, document: &Document, page: u32, address: &crate::NestedCellAddress,
    ) -> Result<(DocumentFormat, String, [u8; 32]), DocumentError> {
        use sha2::{Digest, Sha256};
        let proof = document.nested_bottom_caption_evidence(page, &engine_nested_cell(address)).map_err(edit_error)?;
        let mut digest = Sha256::new();
        digest.update(b"jueony/nested-bottom-caption/1\0");
        let mut owner = |owner: &rhwp_wrap::ProjectedTableOwner| {
            digest.update((owner.anchor.section as u64).to_le_bytes());
            digest.update((owner.anchor.paragraph as u64).to_le_bytes());
            digest.update((owner.ancestors.len() as u64).to_le_bytes());
            for step in &owner.ancestors {
                for value in [step.control, step.cell, step.paragraph] {
                    digest.update((value as u64).to_le_bytes());
                }
            }
            digest.update((owner.control as u64).to_le_bytes());
        };
        owner(&proof.owner);
        for cell in &proof.cells { owner(&cell.owner); }
        digest.update((proof.cells.len() as u64).to_le_bytes());
        for cell in &proof.cells {
            digest.update((cell.model_cell as u64).to_le_bytes());
            for value in [cell.rows.start, cell.rows.end, cell.columns.start, cell.columns.end] {
                digest.update(value.to_le_bytes());
            }
            for value in cell.bounds { digest.update(value.to_le_bytes()); }
        }
        digest.update(proof.resolved_format);
        digest.update(proof.caption_width.to_le_bytes());
        digest.update(proof.caption_max_width.to_le_bytes());
        digest.update(proof.caption_spacing.to_le_bytes());
        for value in [proof.run.x, proof.run.y, proof.run.width, proof.run.height, proof.run.baseline] {
            digest.update(value.to_le_bytes());
        }
        let format = match proof.format {
            rhwp_wrap::DocumentFormat::Hwp => DocumentFormat::Hwp,
            rhwp_wrap::DocumentFormat::Hwpx => DocumentFormat::Hwpx,
        };
        Ok((format, proof.text, digest.finalize().into()))
    }

    fn nested_top_caption_evidence_for_mode(
        &self, document: &Document, page: u32, address: &crate::NestedCellAddress, hangul: bool,
    ) -> Result<(DocumentFormat, String, [u8; 32]), DocumentError> {
        use sha2::{Digest, Sha256};
        let address = engine_nested_cell(address);
        fn digest_evidence<const RUNS: usize>(evidence: rhwp_wrap::NestedTopCaptionEvidence<RUNS>)
            -> Result<(DocumentFormat, String, [u8; 32]), DocumentError>
        {
            let mut digest = Sha256::new();
            match evidence.owner.ancestors.as_slice() {
                // Depth one keeps its recorded layout, so existing recordings still replay.
                [ancestor] => {
                    digest.update(b"jueony/nested-top-caption/1\0");
                    for value in [evidence.owner.anchor.section, evidence.owner.anchor.paragraph,
                        ancestor.control, ancestor.cell, ancestor.paragraph, evidence.owner.control]
                    {
                        digest.update((value as u64).to_le_bytes());
                    }
                }
                [] => return Err(DocumentError::Unsupported),
                // A deeper owner names every step under its own tag, length first.
                ancestors => {
                    digest.update(b"jueony/nested-top-caption/2\0");
                    for value in [evidence.owner.anchor.section, evidence.owner.anchor.paragraph, ancestors.len()] {
                        digest.update((value as u64).to_le_bytes());
                    }
                    for step in ancestors {
                        for value in [step.control, step.cell, step.paragraph] {
                            digest.update((value as u64).to_le_bytes());
                        }
                    }
                    digest.update((evidence.owner.control as u64).to_le_bytes());
                }
            }
            digest.update(evidence.resolved_format);
            digest.update(evidence.caption_width.to_le_bytes());
            digest.update(evidence.caption_max_width.to_le_bytes());
            digest.update(evidence.caption_spacing.to_le_bytes());
            for run in evidence.runs {
                for value in [run.x, run.y, run.width, run.height, run.baseline] {
                    digest.update(value.to_le_bytes());
                }
            }
            Ok((match evidence.format { rhwp_wrap::DocumentFormat::Hwp => DocumentFormat::Hwp, rhwp_wrap::DocumentFormat::Hwpx => DocumentFormat::Hwpx }, evidence.text, digest.finalize().into()))
        }
        if hangul {
            digest_evidence(document.nested_top_hangul_caption_evidence(page, &address).map_err(edit_error)?)
        } else {
            digest_evidence(document.nested_top_caption_evidence(page, &address).map_err(edit_error)?)
        }
    }

    fn read_positioned_nested_caption<'a>(
        &self, document: &'a Document, page: u32, address: &crate::NestedCellAddress, direction: crate::NestedCaptionDirection,
    ) -> Result<&'a str, DocumentError> {
        document.read_positioned_nested_caption(page, &engine_nested_cell(address), engine_caption_direction(direction))
            .map_err(edit_error)
    }

    fn replace_positioned_nested_caption(
        &self, document: &mut Document, page: u32, address: &crate::NestedCellAddress,
        source: &str, replacement: &str, direction: crate::NestedCaptionDirection,
    ) -> Result<bool, DocumentError> {
        document.replace_positioned_nested_caption(
            page, &engine_nested_cell(address), source, replacement, engine_caption_direction(direction),
        ).map_err(edit_error)
    }

    fn inspect_nested_vertical_caption_creation(
        &self, document: &Document, page: u32, address: &crate::NestedCellAddress, direction: crate::NestedVerticalCaption,
    ) -> Result<(), DocumentError> {
        document.prepare_nested_vertical_caption_creation(page, &engine_nested_cell(address), engine_vertical_caption(direction))
            .map(|_| ()).map_err(edit_error)
    }

    fn create_nested_vertical_caption(
        &self, document: &mut Document, page: u32, address: &crate::NestedCellAddress, direction: crate::NestedVerticalCaption, text: &str,
    ) -> Result<(), DocumentError> {
        let address = engine_nested_cell(address);
        let approval = document.prepare_nested_vertical_caption_creation(page, &address, engine_vertical_caption(direction)).map_err(edit_error)?;
        document.create_nested_vertical_caption(page, &address, approval, text).map_err(edit_error)
    }

    fn inspect_nested_vertical_caption_removal(
        &self, document: &Document, page: u32, address: &crate::NestedCellAddress, direction: crate::NestedVerticalCaption,
    ) -> Result<String, DocumentError> {
        document.prepare_nested_vertical_caption_removal(page, &engine_nested_cell(address), engine_vertical_caption(direction))
            .map(|target| target.text().to_owned()).map_err(edit_error)
    }

    fn remove_nested_vertical_caption(
        &self, document: &mut Document, page: u32, address: &crate::NestedCellAddress, direction: crate::NestedVerticalCaption,
        source: &str,
    ) -> Result<(), DocumentError> {
        let address = engine_nested_cell(address);
        let target = document.prepare_nested_vertical_caption_removal(page, &address, engine_vertical_caption(direction)).map_err(edit_error)?;
        if target.text() != source { return Err(DocumentError::StaleVersion); }
        document.remove_nested_vertical_caption(page, &address, target).map_err(edit_error)
    }

    fn delete_cell_word(
        &self, document: &mut Document, address: &crate::NestedCellAddress,
        bytes: Option<Range<usize>>, join_next: bool,
    ) -> Result<Option<usize>, DocumentError> {
        document.delete_cell_word(&engine_nested_cell(address), bytes, join_next).map_err(edit_error)
    }

    fn type_nested_cell_text(
        &self, document: &mut Document, address: &crate::NestedCellAddress, bytes: Range<usize>, replacement: &str,
    ) -> Result<(usize, bool), DocumentError> {
        let before = document.nested_cell_text(&engine_nested_cell(address)).map_err(edit_error)?.to_owned();
        let caret = document.type_nested_cell_text(&engine_nested_cell(address), bytes, replacement).map_err(edit_error)?;
        let changed = document.nested_cell_text(&engine_nested_cell(address)).map_err(edit_error)? != before;
        Ok((caret, changed))
    }

    fn replace_nested_cell_matches(
        &self, document: &mut Document, matches: &[crate::NestedCellTextMatch], replacement: &str,
    ) -> Result<usize, DocumentError> {
        let ranges: Vec<_> = matches.iter().map(|found| rhwp_wrap::NestedCellRange {
            address: engine_nested_cell(found.address()), bytes: found.bytes(),
        }).collect();
        document.replace_nested_cell_ranges(&ranges, replacement).map_err(edit_error)
    }

    fn replace_cell_ranges(
        &self, document: &mut Document, ranges: &[CellTextRange], replacement: &str,
    ) -> Result<usize, DocumentError> {
        let ranges: Vec<_> = ranges.iter().map(|range| rhwp_wrap::CellTextRange {
            paragraph: engine_cell(range.paragraph), bytes: range.bytes.clone(),
        }).collect();
        document.replace_cell_ranges(&ranges, replacement).map_err(edit_error)
    }

    fn paste_body(
        &self, document: &mut Document, start: TextPosition, end: TextPosition, paragraphs: &[&str],
    ) -> Result<(TextPosition, bool), DocumentError> {
        let position = |at: TextPosition| rhwp_wrap::TextPosition {
            paragraph: body_paragraph(at.paragraph), byte: at.byte,
        };
        let edit = document.paste_body(position(start), position(end), paragraphs).map_err(edit_error)?;
        let changed = edit.changed;
        Ok((returned_caret(edit)?, changed))
    }

    fn text_cut_bold_runs(
        &self, document: &Document, location: crate::DocumentSourceLocation, bytes: std::ops::Range<usize>,
    ) -> Result<Vec<std::ops::Range<usize>>, DocumentError> {
        use rhwp_wrap::ClipboardTextRange;
        let range = match location {
            crate::DocumentSourceLocation::Body(paragraph) =>
                ClipboardTextRange::Body(rhwp_wrap::TextRange { paragraph: body_paragraph(paragraph), bytes }),
            crate::DocumentSourceLocation::Cell(paragraph) =>
                ClipboardTextRange::Cell(rhwp_wrap::CellTextRange { paragraph: engine_cell(paragraph), bytes }),
        };
        document.text_cut_bold_runs(range).map_err(edit_error)
    }

    fn paste_inline_body(
        &self, document: &mut Document, range: TextRange, runs: &[(&str, bool)],
    ) -> Result<(TextPosition, bool), DocumentError> {
        let range = rhwp_wrap::TextRange { paragraph: body_paragraph(range.paragraph), bytes: range.bytes };
        let edit = document.paste_inline_body(range, runs).map_err(edit_error)?;
        let changed = edit.changed;
        Ok((returned_caret(edit)?, changed))
    }

    fn nested_text_cut_bold_runs(
        &self, document: &Document, address: &crate::NestedCellAddress, bytes: std::ops::Range<usize>,
    ) -> Result<Vec<std::ops::Range<usize>>, DocumentError> {
        document.text_cut_bold_runs(rhwp_wrap::ClipboardTextRange::Nested(rhwp_wrap::NestedCellRange {
            address: engine_nested_cell(address), bytes,
        })).map_err(edit_error)
    }

    fn can_insert_page_break(&self, document: &Document, at: TextPosition) -> bool {
        document.can_insert_page_break(rhwp_wrap::TextPosition { paragraph: body_paragraph(at.paragraph), byte: at.byte })
    }

    fn insert_page_break(&self, document: &mut Document, at: TextPosition) -> Result<TextPosition, DocumentError> {
        let at = rhwp_wrap::TextPosition { paragraph: body_paragraph(at.paragraph), byte: at.byte };
        returned_caret(document.insert_page_break(at).map_err(edit_error)?)
    }

    fn table_numbering(&self, document: &Document, table: TableAddress) -> Result<u8, DocumentError> {
        document.table_numbering(engine_table(table)).map_err(edit_error)
    }

    fn set_table_numbering(&self, document: &mut Document, table: TableAddress, kind: u8) -> Result<bool, DocumentError> {
        document.set_table_numbering(engine_table(table), kind).map_err(edit_error)
    }

    fn table_fill_picture(&self, document: &Document, table: TableAddress) -> Result<Option<(u8, Vec<u8>)>, DocumentError> {
        document.table_fill_picture(engine_table(table)).map_err(edit_error)
    }

    fn set_table_fill_picture(&self, document: &mut Document, table: TableAddress, picture: Option<&[u8]>, mode: u8) -> Result<bool, DocumentError> {
        document.set_table_fill_picture(engine_table(table), picture, mode).map_err(edit_error)
    }

    fn table_fill_gradient(&self, document: &Document, table: TableAddress) -> Result<Option<crate::TableGradient>, DocumentError> {
        let gradient = document.table_fill_gradient(engine_table(table)).map_err(edit_error)?;
        Ok(gradient.map(|g| crate::TableGradient {
            start: g.start, end: g.end, kind: g.kind, angle: g.angle, center_x: g.center_x, center_y: g.center_y, blur: g.blur, blur_center: g.blur_center,
        }))
    }

    fn set_table_fill_gradient(&self, document: &mut Document, table: TableAddress, g: crate::TableGradient) -> Result<bool, DocumentError> {
        document.set_table_fill_gradient(engine_table(table), rhwp_wrap::TableGradient {
            start: g.start, end: g.end, kind: g.kind, angle: g.angle, center_x: g.center_x, center_y: g.center_y, blur: g.blur, blur_center: g.blur_center,
        }).map_err(edit_error)
    }

    fn table_fill_pattern(&self, document: &Document, table: TableAddress) -> Result<Option<(u8, [u8; 3])>, DocumentError> {
        document.table_fill_pattern(engine_table(table)).map_err(edit_error)
    }

    fn set_table_fill_pattern(
        &self, document: &mut Document, table: TableAddress, color: Option<[u8; 3]>, pattern: Option<(u8, [u8; 3])>,
    ) -> Result<bool, DocumentError> {
        document.set_table_fill_pattern(engine_table(table), color, pattern).map_err(edit_error)
    }

    fn table_border(&self, document: &Document, table: TableAddress) -> Result<(u8, u8, [u8; 3]), DocumentError> {
        document.table_border(engine_table(table)).map(|border| (border.kind, border.width, border.color)).map_err(edit_error)
    }

    fn set_table_border(&self, document: &mut Document, table: TableAddress, (kind, width, color): (u8, u8, [u8; 3])) -> Result<bool, DocumentError> {
        document.set_table_border(engine_table(table), rhwp_wrap::TableBorder { kind, width, color }).map_err(edit_error)
    }

    fn insert_document(&self, document: &mut Document, at: TextPosition, bytes: &[u8]) -> Result<TextPosition, DocumentError> {
        document.insert_document(engine_position(at), bytes).map(app_position).map_err(edit_error)
    }

    fn clip_read(&self, document: &Document, read: crate::clip_model::ClipRead<'_>) -> Result<crate::clip_model::ClipPiece, DocumentError> {
        clip_calls::read(document, read)
    }

    fn clip_edit(&self, document: &mut Document, edit: crate::clip_model::ClipEdit<'_>) -> Result<Option<crate::clip_model::ClipSpot>, DocumentError> {
        clip_calls::edit(document, edit)
    }

    fn insert_document_with(
        &self, document: &mut Document, at: TextPosition, documents: &[(Vec<u8>, crate::DocumentInsertOptions)],
    ) -> Result<TextPosition, DocumentError> {
        let documents: Vec<_> = documents.iter().map(|(bytes, options)| (bytes.clone(), rhwp_wrap::DocumentInsertOptions {
            keep_characters: options.keep_characters, keep_paragraphs: options.keep_paragraphs, keep_styles: options.keep_styles,
            keep_pages: options.keep_pages, bookmark: options.bookmark.clone(),
        })).collect();
        document.insert_documents(engine_position(at), &documents).map(app_position).map_err(edit_error)
    }

    fn insert_page_number_text(
        &self, document: &mut Document, at: TextPosition, what: crate::PageNumberText, format: u8,
    ) -> Result<TextPosition, DocumentError> {
        document.insert_page_number_text(engine_position(at), engine_number_text(what), format).map(app_position).map_err(edit_error)
    }

    fn insert_page_number_in(
        &self, document: &mut Document, place: &crate::CommentParagraph, byte: usize, what: crate::PageNumberText, format: u8,
    ) -> Result<usize, DocumentError> {
        document.insert_page_number_in(&engine_comment_paragraph(place), byte, engine_number_text(what), format).map_err(edit_error)
    }

    fn paragraph_skips_line_numbers(&self, document: &Document, at: Paragraph) -> Result<bool, DocumentError> {
        document.paragraph_skips_line_numbers(body_paragraph(at)).map_err(edit_error)
    }

    fn set_paragraphs_skip_line_numbers(
        &self, document: &mut Document, section: usize, paragraphs: std::ops::RangeInclusive<usize>, skip: bool,
    ) -> Result<bool, DocumentError> {
        document.set_paragraphs_skip_line_numbers(section, paragraphs, skip).map_err(edit_error)
    }

    fn insert_ole_object(&self, document: &mut Document, at: TextPosition, storage: &[u8], width: u32, height: u32) -> Result<TextPosition, DocumentError> {
        document.insert_ole_object(engine_position(at), storage, rhwp_wrap::PageLength(width), rhwp_wrap::PageLength(height))
            .map(app_position).map_err(edit_error)
    }

    fn edit_pictures(&self, document: &mut Document, edit: &crate::picture_edits::PictureEdit) -> Result<(), DocumentError> {
        picture_edits::edit(document, edit)
    }

    fn document_pictures(&self, document: &Document) -> Vec<crate::picture_edits::DocumentPicture> {
        picture_edits::pictures(document)
    }

    fn picture_query(&self, document: &Document, query: crate::picture_edits::PictureQuery) -> Result<Vec<u8>, DocumentError> {
        picture_edits::query(document, query)
    }

    fn refresh_linked_pictures(&self, document: &mut Document, folder: Option<&std::path::Path>, again: bool) -> (usize, Vec<String>) {
        document.refresh_linked_pictures(folder, again)
    }

    fn body_ole_objects(&self, document: &Document) -> Vec<crate::model::BodyOleObject> {
        document.body_ole_objects().into_iter().map(|object| crate::model::BodyOleObject {
            owner: BodyObjectAddress { anchor: app_paragraph(object.paragraph), control: object.control },
            storage: object.storage,
            width: object.width.0,
            height: object.height.0,
            icon: object.icon,
            link: object.link,
        }).collect()
    }

    fn breaks_line_break_rule(&self, document: &Document) -> bool {
        document.breaks_line_break_rule()
    }

    fn apply_line_break_rule(&self, document: &mut Document) -> Result<(), DocumentError> {
        document.apply_line_break_rule();
        Ok(())
    }

    fn replace_ole_object(&self, document: &mut Document, owner: BodyObjectAddress, storage: &[u8], width: u32, height: u32) -> Result<(), DocumentError> {
        document.replace_ole_object(engine_body_object(owner), storage, rhwp_wrap::PageLength(width), rhwp_wrap::PageLength(height))
            .map_err(edit_error)
    }

    fn resize_ole_object(&self, document: &mut Document, owner: BodyObjectAddress, width: u32, height: u32) -> Result<(), DocumentError> {
        document.resize_ole_object(engine_body_object(owner), rhwp_wrap::PageLength(width), rhwp_wrap::PageLength(height)).map_err(edit_error)
    }

    fn ole_object_frame(&self, document: &Document, owner: BodyObjectAddress) -> Result<crate::model::OleFrame, DocumentError> {
        let frame = document.ole_object_frame(engine_body_object(owner)).ok_or(DocumentError::InvalidRange)?;
        Ok(crate::model::OleFrame {
            width: frame.width, height: frame.height, size_protect: frame.size_protect, treat_as_char: frame.treat_as_char,
            wrap: frame.wrap, horz_rel: frame.horz_rel, horz_offset: frame.horz_offset, vert_rel: frame.vert_rel,
            vert_offset: frame.vert_offset, limit_to_page: frame.limit_to_page, allow_overlap: frame.allow_overlap,
            keep_with_anchor: frame.keep_with_anchor, locked: frame.locked, numbering: frame.numbering,
            description: frame.description, margin: frame.margin,
            line_color: frame.line_color, line_width: frame.line_width, line_kind: frame.line_kind,
            caption: frame.caption, caption_width: frame.caption_width, caption_gap: frame.caption_gap,
            caption_full_width: frame.caption_full_width,
        })
    }

    fn set_ole_object_frame(&self, document: &mut Document, owner: BodyObjectAddress, frame: &crate::model::OleFrame) -> Result<bool, DocumentError> {
        let frame = rhwp_wrap::OleFrame {
            width: frame.width, height: frame.height, size_protect: frame.size_protect, treat_as_char: frame.treat_as_char,
            wrap: frame.wrap, horz_rel: frame.horz_rel, horz_offset: frame.horz_offset, vert_rel: frame.vert_rel,
            vert_offset: frame.vert_offset, limit_to_page: frame.limit_to_page, allow_overlap: frame.allow_overlap,
            keep_with_anchor: frame.keep_with_anchor, locked: frame.locked, numbering: frame.numbering,
            description: frame.description.clone(), margin: frame.margin,
            line_color: frame.line_color, line_width: frame.line_width, line_kind: frame.line_kind,
            caption: frame.caption, caption_width: frame.caption_width, caption_gap: frame.caption_gap,
            caption_full_width: frame.caption_full_width,
        };
        document.set_ole_object_frame(engine_body_object(owner), &frame).map_err(edit_error)
    }

    fn object_look(&self, document: &Document, owner: BodyObjectAddress) -> Result<ObjectLook, DocumentError> {
        document.object_look(engine_body_object(owner)).ok_or(DocumentError::InvalidRange)
    }

    fn object_fill_picture(&self, document: &Document, owner: BodyObjectAddress) -> Option<Vec<u8>> {
        document.object_fill_picture(engine_body_object(owner))
    }

    fn linked_text_boxes(&self, document: &Document, owner: BodyObjectAddress) -> (Option<BodyObjectAddress>, Option<BodyObjectAddress>) {
        let (before, after) = document.linked_text_boxes(engine_body_object(owner));
        (before.map(linked_body_object), after.map(linked_body_object))
    }

    fn change_objects(&self, document: &mut Document, change: &crate::ObjectChange) -> Result<bool, DocumentError> {
        use crate::{ObjectChange as Change, ObjectOrder as Order};
        let owners = |objects: &[BodyObjectAddress]| objects.iter().copied().map(engine_body_object).collect::<Vec<_>>();
        match change {
            Change::Looks(looks) => {
                let looks: Vec<_> = looks.iter().map(|(owner, look)| (engine_body_object(*owner), look.clone())).collect();
                document.set_object_looks(&looks)
            }
            Change::Order(objects, order) => document.reorder_objects(&owners(objects), match order {
                Order::Forward => rhwp_wrap::ObjectOrder::Forward,
                Order::Backward => rhwp_wrap::ObjectOrder::Backward,
                Order::Front => rhwp_wrap::ObjectOrder::Front,
                Order::Back => rhwp_wrap::ObjectOrder::Back,
            }),
            Change::Align { page, objects, how } => document.align_objects(*page, &owners(objects), *how),
            Change::AddTextBox(owner) => document.add_shape_text_box(engine_body_object(*owner)),
            Change::RemoveTextBox(owner) => document.remove_shape_text_box(engine_body_object(*owner)),
            Change::LinkTextBoxes(from, to) =>
                document.link_text_box_places(story_screen_calls::engine_box(*from), story_screen_calls::engine_box(*to)),
            Change::UnlinkTextBox(owner) => document.unlink_text_box(engine_body_object(*owner)),
        }.map(|edit| edit.changed).map_err(edit_error)
    }

    fn set_ole_object_icon(&self, document: &mut Document, owner: BodyObjectAddress, icon: bool) -> Result<(), DocumentError> {
        document.set_ole_object_icon(engine_body_object(owner), icon).map_err(edit_error)
    }

    fn set_ole_object_link(&self, document: &mut Document, owner: BodyObjectAddress, link: bool) -> Result<(), DocumentError> {
        document.set_ole_object_link(engine_body_object(owner), link).map_err(edit_error)
    }

    fn insert_mail_merge_field(&self, document: &mut Document, at: TextPosition, name: &str) -> Result<TextPosition, DocumentError> {
        document.insert_mail_merge_field(engine_position(at), name).map(app_position).map_err(edit_error)
    }

    fn insert_mail_merge_field_in_cell(
        &self, document: &mut Document, at: crate::CellTextPosition, name: &str,
    ) -> Result<crate::CellTextPosition, DocumentError> {
        let engine_at = rhwp_wrap::CellTextPosition { paragraph: engine_cell(at.paragraph), byte: at.byte };
        document.insert_mail_merge_field_in_cell(engine_at, name)
            .map(|after| crate::CellTextPosition { paragraph: at.paragraph, byte: after.byte })
            .map_err(edit_error)
    }

    fn insert_field_input(&self, document: &mut Document, at: TextPosition, spec: &crate::FieldInputSpec, editable: bool) -> Result<TextPosition, DocumentError> {
        document.insert_field_input(engine_position(at), &engine_field_input(spec.clone()), editable).map(app_position).map_err(edit_error)
    }

    fn mark_contents(&self, document: &mut Document, paragraph: Paragraph, hide: bool) -> Result<bool, DocumentError> {
        document.mark_contents(body_paragraph(paragraph), hide).map_err(edit_error)
    }

    fn contents_marks(&self, document: &Document) -> Vec<(Paragraph, bool, bool)> {
        document.body_contents_marks().into_iter().map(|(at, marks)| (app_paragraph(at), marks.title, marks.hidden)).collect()
    }

    fn mail_merge_fields(&self, document: &Document) -> Vec<String> {
        document.mail_merge_fields().into_iter().map(|field| field.name).collect()
    }

    fn mail_merge(&self, document: &Document, records: &[Vec<(String, String)>], continue_pages: bool) -> Result<Vec<u8>, DocumentError> {
        let merged = document.mail_merge_with(records, continue_pages).map_err(edit_error)?;
        merged.encode(rhwp_wrap::DocumentFormat::Hwpx).map_err(|_| DocumentError::Unsupported)
    }

    fn can_insert_column_break(&self, document: &Document, at: TextPosition) -> bool {
        document.can_insert_column_break(rhwp_wrap::TextPosition { paragraph: body_paragraph(at.paragraph), byte: at.byte })
    }

    fn insert_column_break(&self, document: &mut Document, at: TextPosition) -> Result<TextPosition, DocumentError> {
        let at = rhwp_wrap::TextPosition { paragraph: body_paragraph(at.paragraph), byte: at.byte };
        returned_caret(document.insert_column_break(at).map_err(edit_error)?)
    }

    fn region_columns_at(&self, document: &Document, at: Paragraph) -> Result<(u8, crate::PageLength), DocumentError> {
        document.region_columns_at(body_paragraph(at)).map(|(count, gap)| (count, crate::PageLength(gap.0))).map_err(edit_error)
    }

    fn table_column_width_at(&self, document: &Document, at: Paragraph) -> Result<crate::PageLength, DocumentError> {
        document.table_column_width_at(body_paragraph(at)).map(|width| crate::PageLength(width.0)).map_err(edit_error)
    }

    fn can_insert_multi_column_break(&self, document: &Document, at: TextPosition) -> bool {
        document.can_insert_multi_column_break(rhwp_wrap::TextPosition { paragraph: body_paragraph(at.paragraph), byte: at.byte })
    }

    fn insert_multi_column_break(
        &self, document: &mut Document, at: TextPosition, count: u8, gap: crate::PageLength,
    ) -> Result<TextPosition, DocumentError> {
        let at = rhwp_wrap::TextPosition { paragraph: body_paragraph(at.paragraph), byte: at.byte };
        returned_caret(document.insert_multi_column_break(at, count, rhwp_wrap::PageLength(gap.0)).map_err(edit_error)?)
    }

    fn split_paragraph(
        &self,
        document: &mut Document,
        at: TextPosition,
    ) -> Result<TextPosition, DocumentError> {
        let at = rhwp_wrap::TextPosition {
            paragraph: body_paragraph(at.paragraph),
            byte: at.byte,
        };
        returned_caret(document.apply(DocumentEdit::SplitParagraph { at }).map_err(edit_error)?)
    }

    fn check_body_format_source(&self, doc: &Document, source: TextPosition) -> Result<(), DocumentError> {
        doc.check_body_format_source(engine_position(source)).map_err(edit_error)
    }

    fn copy_body_format(&self, doc: &mut Document, source: TextPosition, start: TextPosition, end: TextPosition) -> Result<bool, DocumentError> {
        doc.copy_body_format(engine_position(source), engine_position(start), engine_position(end)).map_err(edit_error)
    }

    fn copy_body_format_parts(
        &self, doc: &mut Document, source: TextPosition, start: TextPosition, end: TextPosition, characters: bool, paragraphs: bool,
    ) -> Result<bool, DocumentError> {
        doc.copy_body_format_parts(engine_position(source), engine_position(start), engine_position(end), characters, paragraphs)
            .map_err(edit_error)
    }

    fn copy_body_format_to_cells(
        &self, doc: &mut Document, source: TextPosition, cells: &[CellParagraph], characters: bool, paragraphs: bool,
    ) -> Result<bool, DocumentError> {
        let cells: Vec<_> = cells.iter().copied().map(engine_cell).collect();
        doc.copy_body_format_to_cells(engine_position(source), &cells, characters, paragraphs).map_err(edit_error)
    }

    fn cells_state(&self, doc: &Document, at: &crate::cell_looks::CellsRange) -> Result<cell_looks::CellsState, DocumentError> {
        cell_looks::cells_state(doc, at)
    }

    fn edit_cells(&self, doc: &mut Document, at: &crate::cell_looks::CellsRange, edits: &[cell_looks::CellsEdit]) -> Result<bool, DocumentError> {
        cell_looks::edit_cells(doc, at, edits)
    }

    fn caption_state(&self, doc: &Document, owner: BodyObjectAddress) -> Result<Option<(cell_looks::CaptionPlace, Vec<String>)>, DocumentError> {
        cell_looks::caption_state(doc, owner)
    }

    fn edit_caption(&self, doc: &mut Document, owner: BodyObjectAddress, edit: &cell_looks::CaptionEdit) -> Result<bool, DocumentError> {
        cell_looks::edit_caption(doc, owner, edit)
    }

    fn create_table_caption(&self, doc: &mut Document, table: TableAddress, text: &str) -> Result<(), DocumentError> {
        doc.create_table_caption(engine_table(table), text).map_err(edit_error)
    }

    fn create_object_caption(&self, doc: &mut Document, object: BodyObjectAddress, text: &str) -> Result<(), DocumentError> {
        doc.create_object_caption(engine_body_object(object), text).map_err(edit_error)
    }

    fn join_paragraphs(
        &self,
        document: &mut Document,
        first: Paragraph,
    ) -> Result<TextPosition, DocumentError> {
        let first = body_paragraph(first);
        returned_caret(document.apply(DocumentEdit::JoinParagraphs { first }).map_err(edit_error)?)
    }

    fn insert_section_break(&self, document: &mut Document, at: TextPosition) -> Result<TextPosition, DocumentError> {
        let at = rhwp_wrap::TextPosition {
            paragraph: body_paragraph(at.paragraph),
            byte: at.byte,
        };
        returned_caret(document.insert_section_break(at).map_err(edit_error)?)
    }

    fn insert_table(
        &self,
        document: &mut Document,
        at: TextPosition,
        rows: u16,
        columns: u16,
    ) -> Result<(), DocumentError> {
        let at = rhwp_wrap::TextPosition {
            paragraph: body_paragraph(at.paragraph),
            byte: at.byte,
        };
        document.apply(DocumentEdit::InsertTable { at, rows, columns })
            .map(|_| ())
            .map_err(edit_error)
    }

    fn table_cell_edges(&self, document: &Document, table: TableAddress) -> Option<Vec<(u16, u16, [bool; 4])>> {
        document.table_cell_edges(engine_table(table))
    }

    fn table_cell_lines(&self, document: &Document, table: TableAddress) -> Option<Vec<(u16, u16, [(u8, u16, [u8; 3]); 4])>> {
        document.table_cell_lines(engine_table(table))
    }

    fn table_line_color(&self, document: &Document, table: TableAddress) -> Option<[u8; 3]> {
        document.table_line_color(engine_table(table))
    }

    fn insert_memo(&self, document: &mut Document, at: TextPosition, text: &str, author: &str) -> Result<(), DocumentError> {
        document.apply(DocumentEdit::InsertMemo { at: engine_position(at), text, author })
            .map(|_| ())
            .map_err(edit_error)
    }

    fn insert_input_field(&self, document: &mut Document, at: TextPosition, guide: &str) -> Result<(), DocumentError> {
        document.apply(DocumentEdit::InsertInputField { at: engine_position(at), guide })
            .map(|_| ())
            .map_err(edit_error)
    }

    fn insert_shape(&self, document: &mut Document, at: TextPosition, kind: u8, size: (PageLength, PageLength), offset: (PageLength, PageLength), text: &str) -> Result<(), DocumentError> {
        let length = |value: PageLength| rhwp_wrap::PageLength(value.0);
        document.apply(DocumentEdit::InsertShape { at: engine_position(at), kind, size: (length(size.0), length(size.1)), offset: (length(offset.0), length(offset.1)), text })
            .map_err(edit_error)?;
        // 새 그리기 속성: a drawn shape takes the line, fill and shadow set for new ones, in the same edit.
        if kind < 8 && crate::has_new_object_look() {
            if let Some(object) = document.front_object(at.paragraph.section) {
                if let Some(mut look) = document.object_look(object) {
                    crate::apply_new_object_look(&mut look);
                    // A shape that cannot take it keeps the look it was drawn with.
                    let _ = document.set_object_looks(&[(object, look)]);
                }
            }
        }
        Ok(())
    }

    fn insert_form_object(&self, document: &mut Document, at: TextPosition, kind: u8) -> Result<(), DocumentError> {
        document.apply(DocumentEdit::InsertFormObject { at: engine_position(at), kind })
            .map(|_| ())
            .map_err(edit_error)
    }

    fn insert_new_number(&self, document: &mut Document, at: TextPosition, kind: u8, start: u16) -> Result<(), DocumentError> {
        document.apply(DocumentEdit::InsertNewNumber { at: engine_position(at), kind, start })
            .map(|_| ())
            .map_err(edit_error)
    }

    fn insert_char_overlap(&self, document: &mut Document, range: TextRange, chars: &str, shape: u8, size: i8, inside: bool) -> Result<(), DocumentError> {
        let range = rhwp_wrap::TextRange { paragraph: body_paragraph(range.paragraph), bytes: range.bytes };
        document.insert_char_overlap(range, chars, shape, size, inside).map(|_| ()).map_err(edit_error)
    }

    fn body_char_overlaps(&self, document: &Document, paragraph: Paragraph) -> Vec<TextPosition> {
        document.body_char_overlaps(body_paragraph(paragraph)).into_iter().map(app_position).collect()
    }

    fn delete_char_overlap(&self, document: &mut Document, at: TextPosition) -> Result<(), DocumentError> {
        document.delete_char_overlap(engine_position(at)).map(|_| ()).map_err(edit_error)
    }

    fn story_char_overlaps(&self, document: &Document, paragraph: crate::StoryParagraph) -> Vec<(usize, crate::ModifyData)> {
        document.story_char_overlaps(engine_story_paragraph(paragraph)).into_iter()
            .filter_map(|(byte, data)| match data {
                rhwp_wrap::ModifyData::CharOverlap { chars, shape, size, inside } => Some((byte, crate::ModifyData::CharOverlap { chars, shape, size, inside })),
                _ => None,
            })
            .collect()
    }

    fn insert_story_char_overlap(
        &self, document: &mut Document, paragraph: crate::StoryParagraph, bytes: std::ops::Range<usize>,
        chars: &str, shape: u8, size: i8, inside: bool,
    ) -> Result<usize, DocumentError> {
        document.insert_story_char_overlap(engine_story_paragraph(paragraph), bytes, chars, shape, size, inside).map_err(edit_error)
    }

    fn change_story_char_overlap(
        &self, document: &mut Document, paragraph: crate::StoryParagraph, at: usize, change: Option<(&str, u8, i8, bool)>,
    ) -> Result<(), DocumentError> {
        document.change_story_char_overlap(engine_story_paragraph(paragraph), at, change).map_err(edit_error)
    }

    fn type_before_char_overlap(&self, document: &mut Document, at: TextPosition, text: &str) -> Result<(), DocumentError> {
        document.type_before_char_overlap(engine_position(at), text).map(|_| ()).map_err(edit_error)
    }

    fn paragraph_starts_with_table(&self, document: &Document, paragraph: Paragraph) -> bool {
        document.paragraph_starts_with_table(body_paragraph(paragraph))
    }

    fn add_body_index_mark(&self, document: &mut Document, at: TextPosition, first: &str, second: &str) -> Result<(), DocumentError> {
        document.add_body_index_mark(engine_position(at), first, second).map_err(edit_error)
    }

    fn body_index_marks(&self, document: &Document) -> Vec<(String, String)> {
        document.body_index_marks()
    }

    fn paragraph_page_hide(&self, document: &Document, paragraph: Paragraph) -> [bool; 6] {
        document.paragraph_page_hide(body_paragraph(paragraph))
    }

    fn set_paragraph_page_hide(&self, document: &mut Document, paragraph: Paragraph, flags: [bool; 6]) -> Result<bool, DocumentError> {
        document.set_paragraph_page_hide(body_paragraph(paragraph), flags).map_err(edit_error)
    }

    fn type_before_table(&self, document: &mut Document, paragraph: Paragraph, text: &str) -> Result<(), DocumentError> {
        document.type_before_table(body_paragraph(paragraph), text).map(|_| ()).map_err(edit_error)
    }

    fn type_before_story_char_overlap(
        &self, document: &mut Document, paragraph: crate::StoryParagraph, at: usize, text: &str,
    ) -> Result<usize, DocumentError> {
        document.type_before_story_char_overlap(engine_story_paragraph(paragraph), at, text).map_err(edit_error)
    }

    fn story_paragraph_text(&self, document: &Document, paragraph: crate::StoryParagraph) -> Result<String, DocumentError> {
        document.story_paragraph_text(engine_story_paragraph(paragraph)).map(str::to_owned).map_err(edit_error)
    }

    fn story_overlap_text(&self, document: &Document, paragraph: crate::StoryParagraph) -> Result<String, DocumentError> {
        document.story_overlap_text(engine_story_paragraph(paragraph)).map_err(edit_error)
    }

    fn replace_story_overlap_text(
        &self, document: &mut Document, paragraph: crate::StoryParagraph, original: &str, edited: &str,
    ) -> Result<bool, DocumentError> {
        document.replace_story_overlap_text(engine_story_paragraph(paragraph), original, edited).map_err(edit_error)
    }

    fn nested_cell_char_overlaps(&self, document: &Document, address: &crate::NestedCellAddress) -> Vec<(usize, crate::ModifyData)> {
        document.nested_cell_char_overlaps(&engine_nested_cell(address)).into_iter()
            .filter_map(|(byte, data)| match data {
                rhwp_wrap::ModifyData::CharOverlap { chars, shape, size, inside } => Some((byte, crate::ModifyData::CharOverlap { chars, shape, size, inside })),
                _ => None,
            })
            .collect()
    }

    fn insert_nested_cell_char_overlap(
        &self, document: &mut Document, address: &crate::NestedCellAddress, bytes: std::ops::Range<usize>,
        chars: &str, shape: u8, size: i8, inside: bool,
    ) -> Result<usize, DocumentError> {
        document.insert_nested_cell_char_overlap(&engine_nested_cell(address), bytes, chars, shape, size, inside).map_err(edit_error)
    }

    fn change_nested_cell_char_overlap(
        &self, document: &mut Document, address: &crate::NestedCellAddress, at: usize, change: Option<(&str, u8, i8, bool)>,
    ) -> Result<(), DocumentError> {
        document.change_nested_cell_char_overlap(&engine_nested_cell(address), at, change).map_err(edit_error)
    }

    fn type_before_nested_cell_char_overlap(
        &self, document: &mut Document, address: &crate::NestedCellAddress, at: usize, text: &str,
    ) -> Result<usize, DocumentError> {
        document.type_before_nested_cell_char_overlap(&engine_nested_cell(address), at, text).map_err(edit_error)
    }

    fn char_overlap_caret_sides(&self, document: &Document, caret: BodyCaretRect) -> Option<(BodyCaretRect, BodyCaretRect)> {
        let engine = engine_caret(caret);
        document.char_overlap_caret_sides(engine).map(|(before, after)| (app_caret(before), app_caret(after)))
    }

    fn insert_ruby(&self, document: &mut Document, range: TextRange, ruby: &crate::BodyRuby) -> Result<(), DocumentError> {
        let range = rhwp_wrap::TextRange { paragraph: body_paragraph(range.paragraph), bytes: range.bytes };
        document.apply(DocumentEdit::InsertRuby { range, main: &ruby.main, ruby: &ruby.ruby, below: ruby.below, style: ruby.style })
            .map(|_| ())
            .map_err(edit_error)
    }

    fn change_ruby(&self, document: &mut Document, at: TextPosition, ruby: Option<&crate::BodyRuby>) -> Result<TextPosition, DocumentError> {
        let edit = match ruby {
            Some(ruby) => DocumentEdit::EditRuby { at: engine_position(at), main: &ruby.main, ruby: &ruby.ruby, below: ruby.below, style: ruby.style },
            None => DocumentEdit::RemoveRuby { at: engine_position(at) },
        };
        let applied = document.apply(edit).map_err(edit_error)?;
        Ok(applied.insertion_end.map_or(at, app_position))
    }

    fn body_rubies(&self, document: &Document, paragraph: Paragraph) -> Vec<(TextPosition, crate::BodyRuby)> {
        document.body_rubies(body_paragraph(paragraph)).into_iter()
            .map(|found| (app_position(found.at), crate::BodyRuby { main: found.main, ruby: found.ruby, below: found.below, style: found.style }))
            .collect()
    }

    fn insert_cell_ruby(&self, document: &mut Document, range: crate::CellTextRange, ruby: &crate::BodyRuby) -> Result<crate::CellTextPosition, DocumentError> {
        let paragraph = range.paragraph;
        let range = rhwp_wrap::CellTextRange { paragraph: engine_cell(paragraph), bytes: range.bytes };
        document.insert_cell_ruby(range, &ruby.main, &ruby.ruby, ruby.below, ruby.style)
            .map(|at| crate::CellTextPosition { paragraph, byte: at.byte })
            .map_err(edit_error)
    }

    fn change_cell_ruby(
        &self, document: &mut Document, at: crate::CellTextPosition, ruby: Option<&crate::BodyRuby>,
    ) -> Result<crate::CellTextPosition, DocumentError> {
        let engine_at = rhwp_wrap::CellTextPosition { paragraph: engine_cell(at.paragraph), byte: at.byte };
        document.change_cell_ruby(engine_at, ruby.map(|ruby| (ruby.main.as_str(), ruby.ruby.as_str(), ruby.below, ruby.style)))
            .map(|after| crate::CellTextPosition { paragraph: at.paragraph, byte: after.byte })
            .map_err(edit_error)
    }

    fn cell_fields(&self, document: &Document, paragraph: crate::CellParagraph) -> Vec<(std::ops::Range<usize>, bool, &'static str)> {
        document.cell_fields(engine_cell(paragraph)).unwrap_or_default().into_iter()
            .map(|field| (field.bytes, field.whole, field.label))
            .collect()
    }

    fn delete_cell_field(
        &self, document: &mut Document, at: crate::CellTextPosition, back: bool,
    ) -> Result<crate::CellTextPosition, DocumentError> {
        let engine_at = rhwp_wrap::CellTextPosition { paragraph: engine_cell(at.paragraph), byte: at.byte };
        document.delete_cell_field(engine_at, back)
            .map(|after| crate::CellTextPosition { paragraph: at.paragraph, byte: after.byte })
            .map_err(edit_error)
    }

    fn type_into_cell_field(
        &self, document: &mut Document, at: crate::CellTextPosition, at_start: bool, text: &str,
    ) -> Result<crate::CellTextPosition, DocumentError> {
        let engine_at = rhwp_wrap::CellTextPosition { paragraph: engine_cell(at.paragraph), byte: at.byte };
        document.type_into_cell_field(engine_at, at_start, text)
            .map(|after| crate::CellTextPosition { paragraph: at.paragraph, byte: after.byte })
            .map_err(edit_error)
    }

    fn cell_rubies(&self, document: &Document, paragraph: crate::CellParagraph) -> Vec<(crate::CellTextPosition, crate::BodyRuby)> {
        document.cell_rubies(engine_cell(paragraph)).into_iter()
            .map(|found| (
                crate::CellTextPosition { paragraph, byte: found.at.byte },
                crate::BodyRuby { main: found.main, ruby: found.ruby, below: found.below, style: found.style },
            ))
            .collect()
    }

    fn delete_ruby(&self, document: &mut Document, at: TextPosition) -> Result<(), DocumentError> {
        document.apply(DocumentEdit::DeleteRuby { at: engine_position(at) }).map(|_| ()).map_err(edit_error)
    }

    fn type_before_ruby(&self, document: &mut Document, at: TextPosition, text: &str) -> Result<(), DocumentError> {
        document.apply(DocumentEdit::TypeBeforeRuby { at: engine_position(at), text }).map(|_| ()).map_err(edit_error)
    }

    fn ruby_caret_sides(&self, document: &Document, at: TextPosition) -> Option<(BodyCaretRect, BodyCaretRect)> {
        document.ruby_caret_sides(engine_position(at)).map(|(before, after)| (app_caret(before), app_caret(after)))
    }

    fn delete_cell_ruby(&self, document: &mut Document, at: crate::CellTextPosition) -> Result<(), DocumentError> {
        document.delete_cell_ruby(rhwp_wrap::CellTextPosition { paragraph: engine_cell(at.paragraph), byte: at.byte }).map_err(edit_error)
    }

    fn type_before_cell_ruby(
        &self, document: &mut Document, at: crate::CellTextPosition, text: &str,
    ) -> Result<crate::CellTextPosition, DocumentError> {
        let engine_at = rhwp_wrap::CellTextPosition { paragraph: engine_cell(at.paragraph), byte: at.byte };
        document.type_before_cell_ruby(engine_at, text)
            .map(|caret| crate::CellTextPosition { paragraph: at.paragraph, byte: caret.byte })
            .map_err(edit_error)
    }

    fn cell_ruby_caret_sides(&self, document: &Document, at: crate::CellTextPosition) -> Option<(BodyCaretRect, BodyCaretRect)> {
        let engine_at = rhwp_wrap::CellTextPosition { paragraph: engine_cell(at.paragraph), byte: at.byte };
        document.cell_ruby_caret_sides(engine_at).map(|(before, after)| (app_caret(before), app_caret(after)))
    }

    fn modify_target(&self, document: &Document, at: TextPosition) -> Option<crate::ModifyTarget> {
        use crate::ModifyKind as App;
        use rhwp_wrap::ModifyKind as Engine;
        let found = document.modify_target(engine_position(at))?;
        let kind = match found.kind {
            Engine::Table => App::Table,
            Engine::Picture => App::Picture,
            Engine::Equation => App::Equation,
            Engine::Shape => App::Shape,
            Engine::Header => App::Header,
            Engine::Footer => App::Footer,
            Engine::Footnote => App::Footnote,
            Engine::Endnote => App::Endnote,
            Engine::CharOverlap => App::CharOverlap,
            Engine::Ruby => App::Ruby,
            Engine::PageNumberPosition => App::PageNumberPosition,
            Engine::PageHide => App::PageHide,
            Engine::HiddenComment => App::HiddenComment,
            Engine::IndexMark => App::IndexMark,
            Engine::Bookmark => App::Bookmark,
            Engine::Hyperlink => App::Hyperlink,
            Engine::ClickHere => App::ClickHere,
            Engine::FieldInput => App::FieldInput,
            Engine::CrossReference => App::CrossReference,
            Engine::Formula => App::Formula,
            Engine::MailMerge => App::MailMerge,
        };
        let at = app_position(found.at);
        Some(crate::ModifyTarget { kind, at, object: crate::BodyObjectAddress { anchor: at.paragraph, control: found.control } })
    }

    fn modify_data(&self, document: &Document, object: crate::BodyObjectAddress) -> Option<crate::ModifyData> {
        use crate::ModifyData as App;
        use rhwp_wrap::ModifyData as Engine;
        Some(match document.modify_data(body_paragraph(object.anchor), object.control)? {
            Engine::Hyperlink { text, uri } => App::Hyperlink { text, uri },
            Engine::ClickHere { guide, memo, name, editable } => App::ClickHere { guide, memo, name, editable },
            Engine::CharOverlap { chars, shape, size, inside } => App::CharOverlap { chars, shape, size, inside },
            Engine::IndexMark { first, second } => App::IndexMark { first, second },
            Engine::HiddenComment { text, objects } => App::HiddenComment { text, objects },
            Engine::Field { field, editable } => App::Field { field: app_field_input(field), editable },
            Engine::MailMerge { name } => App::MailMerge { name },
            Engine::DateText { text } => App::DateText { text },
            Engine::CrossReference { kind, content, target, shown, link, open } => App::CrossReference { kind, content, target, shown, link, open },
            Engine::Bookmark { name, others } => App::Bookmark { name, others },
        })
    }

    fn set_modify_data(&self, document: &mut Document, object: crate::BodyObjectAddress, data: &crate::ModifyData) -> Result<bool, DocumentError> {
        use crate::ModifyData as App;
        use rhwp_wrap::ModifyData as Engine;
        let data = match data.clone() {
            App::Hyperlink { text, uri } => Engine::Hyperlink { text, uri },
            App::ClickHere { guide, memo, name, editable } => Engine::ClickHere { guide, memo, name, editable },
            App::CharOverlap { chars, shape, size, inside } => Engine::CharOverlap { chars, shape, size, inside },
            App::IndexMark { first, second } => Engine::IndexMark { first, second },
            App::HiddenComment { text, objects } => Engine::HiddenComment { text, objects },
            App::Field { field, editable } => Engine::Field { field: engine_field_input(field), editable },
            App::MailMerge { name } => Engine::MailMerge { name },
            App::DateText { text } => Engine::DateText { text },
            App::CrossReference { kind, content, target, shown, link, open } => Engine::CrossReference { kind, content, target, shown, link, open },
            App::Bookmark { name, others } => Engine::Bookmark { name, others },
        };
        document.set_modify_data(body_paragraph(object.anchor), object.control, &data).map_err(edit_error)
    }

    fn delete_marked_control(&self, document: &mut Document, object: crate::BodyObjectAddress) -> Result<(), DocumentError> {
        document.delete_marked_control(body_paragraph(object.anchor), object.control).map_err(edit_error)
    }

    fn hidden_comment_story(&self, document: &Document, object: crate::BodyObjectAddress) -> Result<Vec<u8>, DocumentError> {
        document.hidden_comment_story(body_paragraph(object.anchor), object.control).map_err(edit_error)
    }

    fn set_hidden_comment_story(&self, document: &mut Document, object: crate::BodyObjectAddress, story: &[u8]) -> Result<(), DocumentError> {
        document.set_hidden_comment_story(body_paragraph(object.anchor), object.control, story).map_err(edit_error)
    }

    fn insert_hidden_comment(&self, document: &mut Document, at: TextPosition) -> Result<crate::ModifyTarget, DocumentError> {
        let placed = document.insert_hidden_comment(engine_position(at)).map_err(edit_error)?;
        let at = app_position(placed.at);
        Ok(crate::ModifyTarget {
            kind: crate::ModifyKind::HiddenComment, at, object: crate::BodyObjectAddress { anchor: at.paragraph, control: placed.control },
        })
    }

    fn hidden_comments_in(&self, document: &Document, paragraph: &crate::CommentParagraph) -> Vec<(usize, usize)> {
        document.hidden_comments_in(&engine_comment_paragraph(paragraph))
    }

    fn place_caret_rect(&self, document: &Document, place: &crate::CommentParagraph, byte: usize) -> Option<crate::BodyCaretRect> {
        document.place_caret_rect(&engine_comment_paragraph(place), byte).map(app_caret)
    }

    fn insert_hidden_comment_in(&self, document: &mut Document, paragraph: &crate::CommentParagraph, byte: usize) -> Result<usize, DocumentError> {
        document.insert_hidden_comment_in(&engine_comment_paragraph(paragraph), byte).map_err(edit_error)
    }

    fn hidden_comment_story_in(&self, document: &Document, comment: &crate::HiddenCommentAddress) -> Result<Vec<u8>, DocumentError> {
        document.hidden_comment_story_in(&engine_comment_paragraph(&comment.paragraph), comment.control).map_err(edit_error)
    }

    fn set_hidden_comment_story_in(&self, document: &mut Document, comment: &crate::HiddenCommentAddress, story: &[u8]) -> Result<(), DocumentError> {
        document.set_hidden_comment_story_in(&engine_comment_paragraph(&comment.paragraph), comment.control, story).map_err(edit_error)
    }

    fn delete_hidden_comment_in(&self, document: &mut Document, comment: &crate::HiddenCommentAddress) -> Result<(), DocumentError> {
        document.delete_hidden_comment_in(&engine_comment_paragraph(&comment.paragraph), comment.control).map_err(edit_error)
    }

    fn document_stories(&self, document: &Document) -> crate::DocumentStories {
        story_screen_calls::document_stories(document)
    }

    fn page_master(&self, document: &Document, page: u32) -> Option<crate::MasterPageInfo> {
        story_screen_calls::page_master(document, page)
    }

    fn shown_header_footer(&self, document: &Document, page: u32, kind: HeaderFooterKind) -> Option<HeaderFooterAddress> {
        story_screen_calls::shown_header_footer(document, page, kind)
    }

    fn story_screen(&self, document: &Document, story: crate::EditedStory, page: u32) -> Result<crate::StoryScreen, DocumentError> {
        story_screen_calls::story_screen(document, story, page)
    }

    fn text_box_at(&self, document: &Document, page: u32, x: f64, y: f64) -> Option<crate::TextBoxPlace> {
        story_screen_calls::text_box_at(document, page, x, y)
    }

    fn text_box_of(&self, document: &Document, path: &crate::ObjectPath) -> Option<crate::TextBoxPlace> {
        story_screen_calls::text_box_of(document, path)
    }

    fn note_screen(
        &self, document: &Document, place: &crate::annotations::ControlPlace, page: u32, typed: Option<&[u8]>,
    ) -> Result<crate::StoryScreen, DocumentError> {
        annotation_calls::note_screen(document, place, page, typed)
    }

    fn set_story_area(&self, document: &mut Document, area: [u32; 4]) -> Result<(), DocumentError> {
        document.set_story_area(area).map_err(edit_error)
    }

    fn change_master_pages(&self, document: &mut Document, change: crate::MasterPageChange) -> Result<Option<crate::EditedStory>, DocumentError> {
        story_screen_calls::change_master_pages(document, change)
    }

    fn create_story_header_footer(
        &self, document: &mut Document, section: usize, kind: HeaderFooterKind, pages: HeaderFooterPages, template: HeaderFooterTemplate,
    ) -> Result<HeaderFooterAddress, DocumentError> {
        story_screen_calls::create_story_header_footer(document, section, kind, pages, template)
    }

    fn insert_page_number(&self, document: &mut Document, at: TextPosition, total: bool) -> Result<TextPosition, DocumentError> {
        story_screen_calls::insert_page_number(document, at, total)
    }

    fn cross_reference_targets(&self, document: &Document) -> Vec<crate::CrossReferenceTarget> {
        document.cross_reference_targets().into_iter().map(app_cross_reference_target).collect()
    }

    fn cross_reference_targets_in_file(&self, bytes: &[u8]) -> Result<Vec<crate::CrossReferenceTarget>, DocumentError> {
        // Only read: the file is not registered as a document and nothing is refreshed.
        let document = rhwp_wrap::open_document(bytes).map_err(open_error)?;
        Ok(document.file_cross_reference_targets().into_iter().map(app_cross_reference_target).collect())
    }

    fn refresh_cross_references(&self, document: &mut Document) -> Vec<(TextPosition, usize, usize)> {
        document.refresh_cross_references().into_iter().map(|(at, before, after)| (app_position(at), before, after)).collect()
    }

    fn insert_cross_reference(
        &self, document: &mut Document, at: TextPosition, kind: u8, content: u8, target: &str, shown: &str, link: bool, open: u8,
    ) -> Result<TextPosition, DocumentError> {
        document.insert_cross_reference(engine_position(at), kind, content, target, shown, link, open).map(app_position).map_err(edit_error)
    }

    fn insert_story_cross_reference(
        &self, document: &mut Document, paragraph: crate::StoryParagraph, byte: usize, kind: u8, content: u8, target: &str, shown: &str, link: bool, open: u8,
    ) -> Result<usize, DocumentError> {
        document.insert_story_cross_reference(engine_story_paragraph(paragraph), byte, kind, content, target, shown, link, open).map_err(edit_error)
    }

    fn set_reference_folder(&self, document: &Document, folder: Option<&std::path::Path>) {
        document.set_reference_folder(folder)
    }

    fn linked_cross_reference_at_point(&self, document: &Document, page_index: u32, x: f64, y: f64) -> Option<(TextPosition, crate::ReferencePlace)> {
        document.linked_cross_reference_at_point(page_index, x, y).map(|(start, place)| {
            let place = match place {
                rhwp_wrap::ReferencePlace::Here(at) => crate::ReferencePlace::Here(app_position(at)),
                rhwp_wrap::ReferencePlace::Gone => crate::ReferencePlace::Gone,
                rhwp_wrap::ReferencePlace::OtherDocument { path, at, open } => crate::ReferencePlace::OtherDocument { path, at: at.map(app_position), open },
            };
            (app_position(start), place)
        })
    }

    fn contents_mark_at(&self, document: &Document, at: TextPosition) -> Option<bool> {
        document.contents_mark_at(engine_position(at))
    }

    fn remove_contents_mark(&self, document: &mut Document, at: TextPosition) -> Result<bool, DocumentError> {
        document.remove_contents_mark(engine_position(at)).map_err(edit_error)
    }

    fn remove_control_codes(&self, document: &mut Document, range: Option<(TextPosition, TextPosition)>, kinds: u8) -> Result<bool, DocumentError> {
        document.apply(DocumentEdit::RemoveControlCodes { range: range.map(|(start, end)| (engine_position(start), engine_position(end))), kinds })
            .map(|applied| applied.changed)
            .map_err(edit_error)
    }

    fn convert_characters(
        &self, document: &mut Document, start: TextPosition, end: TextPosition, conversion: crate::CharacterConversion,
    ) -> Result<bool, DocumentError> {
        let conversion = engine_character_conversion(conversion);
        document.apply(DocumentEdit::ConvertCharacters { start: engine_position(start), end: engine_position(end), conversion })
            .map(|applied| applied.changed)
            .map_err(edit_error)
    }

    fn convert_cell_characters(
        &self, document: &mut Document, span: &crate::CellConversionSpan, conversion: crate::CharacterConversion,
    ) -> Result<bool, DocumentError> {
        let span = engine_conversion_span(span);
        document.apply(DocumentEdit::ConvertCellCharacters { span, conversion: engine_character_conversion(conversion) })
            .map(|applied| applied.changed)
            .map_err(edit_error)
    }

    fn conversion_paragraphs(&self, document: &Document, scope: &crate::ConversionScope) -> Result<Vec<crate::ConversionParagraph>, DocumentError> {
        let scope = match scope {
            crate::ConversionScope::Body { start, end } => rhwp_wrap::ConversionScope::Body { start: engine_position(*start), end: engine_position(*end) },
            crate::ConversionScope::Cell(span) => rhwp_wrap::ConversionScope::Cell(engine_conversion_span(span)),
        };
        let paragraphs = document.conversion_paragraphs(&scope).map_err(edit_error)?;
        Ok(paragraphs.into_iter().map(|paragraph| crate::ConversionParagraph {
            place: app_conversion_place(paragraph.place), text: paragraph.text, bytes: paragraph.bytes, breaks: paragraph.breaks,
        }).collect())
    }

    fn replace_story_characters(&self, document: &mut Document, replacements: &[crate::StoryCharacterReplacement]) -> Result<bool, DocumentError> {
        let replacements: Vec<rhwp_wrap::StoryCharacterReplacement> = replacements.iter().map(|replacement| rhwp_wrap::StoryCharacterReplacement {
            place: engine_conversion_place(&replacement.place), bytes: replacement.bytes.clone(), text: replacement.text.clone(),
        }).collect();
        document.apply(DocumentEdit::ReplaceStoryCharacters { replacements: &replacements })
            .map(|applied| applied.changed)
            .map_err(edit_error)
    }

    fn text_look(&self, document: &Document, target: &crate::text_format::FormatTarget) -> Result<crate::text_format::TextLook, DocumentError> {
        Self::read_text_look(document, target)
    }

    fn format_text(&self, document: &mut Document, request: &crate::text_format::FormatRequest) -> Result<bool, DocumentError> {
        Self::change_text_shapes(document, request)
    }

    fn format_places(&self, document: &Document, target: &crate::text_format::FormatTarget) -> Result<Vec<(crate::ConversionPlace, Range<usize>)>, DocumentError> {
        Self::list_format_places(document, target)
    }

    fn highlighted_runs(&self, document: &Document) -> Vec<(DocumentSourceLocation, Range<usize>)> {
        document.highlighted_runs().into_iter().map(|(location, bytes)| (app_source_location(location), bytes)).collect()
    }

    fn tab_paragraphs(&self, document: &mut Document, places: &[crate::ConversionPlace], add: bool) -> Result<bool, DocumentError> {
        let places: Vec<_> = places.iter().map(engine_conversion_place).collect();
        document.tab_paragraphs(&places, add).map_err(edit_error)
    }

    fn apply_style_set(&self, document: &mut Document, entries: &[crate::text_format::StyleSetEntry]) -> Result<bool, DocumentError> {
        let entries: Vec<_> = entries.iter().map(|entry| rhwp_wrap::StyleSetEntry {
            name: entry.name.clone(), size: entry.size, bold: entry.bold, color: entry.color,
            alignment: engine_paragraph_alignment(entry.alignment), margin_left: entry.margin_left, indent: entry.indent,
            spacing_before: entry.spacing_before, spacing_after: entry.spacing_after, line_spacing: entry.line_spacing,
        }).collect();
        document.apply_style_set(&entries).map_err(edit_error)
    }

    fn numbering_spec(&self, document: &Document, id: u16) -> Option<crate::text_format::NumberingSpec> {
        Self::read_numbering_spec(document, id)
    }

    fn picture_bullets(&self, document: &Document) -> Vec<(u16, Vec<u8>)> {
        document.picture_bullets()
    }

    fn insert_in_story(
        &self, document: &mut Document, place: &crate::ConversionPlace, byte: usize, object: &crate::text_format::StoryObject,
    ) -> Result<usize, DocumentError> {
        Self::put_in_story(document, place, byte, object)
    }

    fn replace_characters(&self, document: &mut Document, replacements: &[crate::CharacterReplacement]) -> Result<bool, DocumentError> {
        let replacements: Vec<rhwp_wrap::CharacterReplacement> = replacements.iter().map(|replacement| rhwp_wrap::CharacterReplacement {
            range: rhwp_wrap::TextRange { paragraph: body_paragraph(replacement.range.paragraph), bytes: replacement.range.bytes.clone() },
            text: replacement.text.clone(),
        }).collect();
        document.apply(DocumentEdit::ReplaceCharacters { replacements: &replacements })
            .map(|applied| applied.changed)
            .map_err(edit_error)
    }

    fn control_code_counts(&self, document: &Document) -> [usize; 6] {
        document.control_code_counts()
    }

    fn delete_body_objects(&self, document: &mut Document, objects: &[BodyObjectAddress]) -> Result<bool, DocumentError> {
        let objects: Vec<rhwp_wrap::BodyObjectAddress> = objects.iter().map(|owner| engine_body_object(*owner)).collect();
        document.delete_body_objects(&objects).map(|applied| applied.changed).map_err(edit_error)
    }

    fn group_body_objects(&self, document: &mut Document, objects: &[BodyObjectAddress]) -> Result<BodyObjectAddress, DocumentError> {
        let objects: Vec<rhwp_wrap::BodyObjectAddress> = objects.iter().map(|owner| engine_body_object(*owner)).collect();
        let (_, group) = document.group_body_objects(&objects).map_err(edit_error)?;
        Ok(BodyObjectAddress { anchor: app_paragraph(group.anchor), control: group.control })
    }

    fn ungroup_body_object(&self, document: &mut Document, object: BodyObjectAddress) -> Result<Vec<BodyObjectAddress>, DocumentError> {
        let (_, children) = document.ungroup_body_object(engine_body_object(object)).map_err(edit_error)?;
        Ok(children.into_iter().map(|child| BodyObjectAddress { anchor: app_paragraph(child.anchor), control: child.control }).collect())
    }

    fn page_drawing_objects(&self, document: &Document, page: u32) -> Vec<(BodyObjectAddress, crate::PageRect, bool)> {
        document.page_drawing_objects(page).into_iter()
            .map(|(owner, bounds, group)| {
                (BodyObjectAddress { anchor: app_paragraph(owner.anchor), control: owner.control }, page_rect(bounds), group)
            })
            .collect()
    }

    fn object_geometry(&self, document: &Document, object: BodyObjectAddress) -> Option<crate::object_geometry::ObjectGeometry> {
        document.object_geometry(engine_body_object(object)).map(app_object_geometry)
    }

    fn object_points(&self, document: &Document, object: BodyObjectAddress) -> Option<(Vec<(i32, i32)>, bool)> {
        document.object_points(engine_body_object(object))
    }

    fn group_leaf_places(&self, document: &Document, page: u32) -> Vec<(BodyObjectAddress, usize, crate::PageRect)> {
        document.group_leaf_places(page).into_iter()
            .map(|(group, leaf, bounds)| (app_body_object(group), leaf, page_rect(bounds))).collect()
    }

    fn edit_object_geometry(&self, document: &mut Document, edit: &crate::object_geometry::ObjectEdit) -> Result<Vec<BodyObjectAddress>, DocumentError> {
        document.edit_object_geometry(&engine_object_edit(edit))
            .map(|chosen| chosen.into_iter().map(app_body_object).collect())
            .map_err(edit_error)
    }

    fn set_object_lock(&self, document: &mut Document, object: Option<BodyObjectAddress>, locked: bool) -> Result<bool, DocumentError> {
        let object = object.map(|owner| (body_paragraph(owner.anchor), owner.control));
        document.apply(DocumentEdit::SetObjectLock { object, locked })
            .map(|applied| applied.changed)
            .map_err(edit_error)
    }

    fn locked_object_count(&self, document: &Document) -> usize {
        document.locked_object_count()
    }

    fn insert_hyperlink(&self, document: &mut Document, range: TextRange, uri: &str) -> Result<(), DocumentError> {
        let range = rhwp_wrap::TextRange { paragraph: engine_position(TextPosition { paragraph: range.paragraph, byte: 0 }).paragraph, bytes: range.bytes };
        document.apply(DocumentEdit::InsertHyperlink { range, uri })
            .map(|_| ())
            .map_err(edit_error)
    }

    fn set_preview_png(&self, document: &mut Document, png: Vec<u8>) -> Result<(), DocumentError> {
        document.set_preview_png(png);
        Ok(())
    }

    fn export_html(&self, document: &Document, title: &str) -> Option<String> {
        document.export_html(title)
    }

    fn conversion_hwpx(&self, document: &Document) -> Option<Vec<u8>> {
        document.conversion_hwpx()
    }

    fn document_copy(&self, bytes: &[u8], part: &crate::CopyPart, format: DocumentFormat) -> Option<Vec<u8>> {
        use crate::CopyPart;
        let part = match part.clone() {
            CopyPart::Whole => rhwp_wrap::CopyPart::Whole,
            CopyPart::Piece => rhwp_wrap::CopyPart::Piece,
            CopyPart::Text { from, to } => rhwp_wrap::CopyPart::Text { from: engine_position(from), to: engine_position(to) },
            CopyPart::CellText { paragraph, bytes } => rhwp_wrap::CopyPart::CellText { paragraph: engine_cell(paragraph), bytes },
            CopyPart::Cells { table, rows, columns } => rhwp_wrap::CopyPart::Cells { table: engine_table(table), rows, columns },
            CopyPart::Object(object) => rhwp_wrap::CopyPart::Object(engine_body_object(object)),
            CopyPart::Phone { width, height, margin } => rhwp_wrap::CopyPart::Phone { width, height, margin },
        };
        rhwp_wrap::document_copy(bytes, &part, match format {
            DocumentFormat::Hwp => rhwp_wrap::DocumentFormat::Hwp,
            DocumentFormat::Hwpx => rhwp_wrap::DocumentFormat::Hwpx,
        })
    }

    fn body_object_description(&self, document: &Document, object: crate::BodyObjectAddress) -> Option<String> {
        document.body_object_description(engine_body_object(object))
    }

    fn body_object_link(&self, document: &Document, object: crate::BodyObjectAddress) -> Option<(String, u32, u8)> {
        document.body_object_link(engine_body_object(object)).map(|(target, kind, open)| (target, kind, u8::try_from(open.min(2)).unwrap_or(0)))
    }

    fn body_object_link_command(&self, document: &Document, object: crate::BodyObjectAddress, child: Option<usize>) -> Option<String> {
        document.body_object_link_command(engine_body_object(object), child)
    }

    fn set_object_link(&self, document: &mut Document, object: crate::BodyObjectAddress, command: Option<&str>) -> Result<bool, DocumentError> {
        document.apply(DocumentEdit::SetObjectLink { object: (body_paragraph(object.anchor), object.control), command })
            .map(|applied| applied.changed)
            .map_err(edit_error)
    }

    fn link_under_point(&self, document: &Document, page_index: u32, x: f64, y: f64) -> bool {
        document.link_under_point(page_index, x, y)
    }

    fn xml_form_streams(&self, document: &Document) -> Option<crate::document_reading::XmlFormStreams> { document_reading::xml_form_streams(document) }
    fn xml_form_fields(&self, document: &Document) -> Vec<crate::document_reading::XmlFormField> { document_reading::xml_form_fields(document) }
    fn edit_xml_form(&self, document: &mut Document, edits: &[crate::document_reading::XmlFormEdit]) -> Result<bool, DocumentError> {
        document_reading::edit_xml_form(document, edits)
    }
    fn reading_content(&self, document: &Document) -> Result<crate::document_reading::ReadingContent, DocumentError> {
        Ok(document_reading::reading_content(document))
    }
    fn add_reading_styles(&self, document: &mut Document, styles: &[crate::document_reading::ReadingStyle]) -> Result<usize, DocumentError> {
        document_reading::add_reading_styles(document, styles)
    }

    fn linked_document(&self, document: &Document) -> Result<Option<String>, DocumentError> {
        Ok(document.linked_document())
    }

    fn set_linked_document(&self, document: &mut Document, path: Option<&str>) -> Result<bool, DocumentError> {
        document.set_linked_document(path).map(|applied| applied.changed).map_err(edit_error)
    }

    fn compatible_program(&self, document: &Document) -> Result<crate::CompatibleProgram, DocumentError> {
        Ok(match document.compatible_program() {
            rhwp_wrap::CompatibleProgram::Hangul => crate::CompatibleProgram::Hangul,
            rhwp_wrap::CompatibleProgram::Hangul2007 => crate::CompatibleProgram::Hangul2007,
            rhwp_wrap::CompatibleProgram::MsWord => crate::CompatibleProgram::MsWord,
            rhwp_wrap::CompatibleProgram::Hunmin => crate::CompatibleProgram::Hunmin,
        })
    }

    fn set_compatible_program(&self, document: &mut Document, program: crate::CompatibleProgram) -> Result<bool, DocumentError> {
        let program = match program {
            crate::CompatibleProgram::Hangul => rhwp_wrap::CompatibleProgram::Hangul,
            crate::CompatibleProgram::Hangul2007 => rhwp_wrap::CompatibleProgram::Hangul2007,
            crate::CompatibleProgram::MsWord => rhwp_wrap::CompatibleProgram::MsWord,
            crate::CompatibleProgram::Hunmin => rhwp_wrap::CompatibleProgram::Hunmin,
        };
        document.set_compatible_program(program).map(|applied| applied.changed).map_err(edit_error)
    }

    fn document_summary(&self, document: &Document) -> Result<([String; 6], bool), DocumentError> {
        document.document_summary().map(|summary| (summary.values, summary.editable)).ok_or(DocumentError::Unsupported)
    }

    fn set_document_summary(&self, document: &mut Document, values: &[String; 6]) -> Result<bool, DocumentError> {
        document.set_document_summary(values).map(|applied| applied.changed).map_err(edit_error)
    }

    fn document_fonts(&self, document: &Document) -> Result<Vec<crate::DocumentFont>, DocumentError> {
        Ok(document.document_fonts().into_iter().map(|font| crate::DocumentFont {
            name: font.name, substitute: font.substitute, used: font.used, embedded: font.embedded,
        }).collect())
    }

    fn document_picture_files(&self, document: &Document) -> Result<Vec<crate::DocumentPictureFile>, DocumentError> {
        Ok(document.document_picture_files().into_iter().map(|picture| crate::DocumentPictureFile {
            name: picture.name, format: picture.format, bytes: picture.bytes, pixels: picture.pixels,
            linked: picture.linked, uses: picture.uses, shown: picture.shown,
        }).collect())
    }

    fn custom_properties(&self, document: &Document) -> Result<Vec<(String, String)>, DocumentError> {
        Ok(document.custom_properties())
    }

    fn set_custom_properties(&self, document: &mut Document, properties: &[(String, String)]) -> Result<bool, DocumentError> {
        document.set_custom_properties(properties).map(|applied| applied.changed).map_err(edit_error)
    }

    fn set_hwp_compression(&self, document: &mut Document, compressed: bool) -> Result<bool, DocumentError> {
        Ok(document.set_hwp_compression(compressed))
    }

    fn document_last_saved_by(&self, document: &Document) -> Result<String, DocumentError> {
        document.document_summary().map(|summary| summary.last_saved_by).ok_or(DocumentError::Unsupported)
    }

    fn summary_title_from_body(&self, document: &Document) -> Result<String, DocumentError> {
        Ok(document.summary_title_from_body())
    }

    fn stamp_save(&self, document: &mut Document, user: &str, now: u64) -> Result<bool, DocumentError> {
        document.stamp_save(user, now).map_err(edit_error)
    }

    fn stamp_created(&self, document: &mut Document, now: u64) -> Result<bool, DocumentError> {
        document.stamp_created(now).map_err(edit_error)
    }

    fn refresh_user_info_fields(&self, document: &mut Document, shown: &[(String, String)]) -> Result<bool, DocumentError> {
        document.refresh_user_info_fields(shown).map(|applied| applied.changed).map_err(edit_error)
    }

    fn note_shape(&self, document: &Document, section: usize, endnote: bool) -> Option<crate::NoteShape> {
        document.note_shape(section, endnote).map(|shape| crate::NoteShape {
            number_format: shape.number_format, user_char: shape.user_char, prefix: shape.prefix, suffix: shape.suffix,
            start_number: shape.start_number, numbering: shape.numbering, placement: shape.placement,
            beneath_text: shape.beneath_text, small_number: shape.small_number, separator_length: shape.separator_length,
            separator_type: shape.separator_type, separator_width: shape.separator_width, separator_color: shape.separator_color,
            above: shape.above, below: shape.below, between: shape.between,
        })
    }

    fn set_note_shapes(&self, document: &mut Document, changes: &[(Option<usize>, bool, crate::NoteShape)]) -> Result<bool, DocumentError> {
        let shapes: Vec<rhwp_wrap::NoteShape> = changes.iter().map(|(_, _, shape)| rhwp_wrap::NoteShape {
            number_format: shape.number_format, user_char: shape.user_char, prefix: shape.prefix, suffix: shape.suffix,
            start_number: shape.start_number, numbering: shape.numbering, placement: shape.placement,
            beneath_text: shape.beneath_text, small_number: shape.small_number, separator_length: shape.separator_length,
            separator_type: shape.separator_type, separator_width: shape.separator_width, separator_color: shape.separator_color,
            above: shape.above, below: shape.below, between: shape.between,
        }).collect();
        let changes: Vec<(Option<usize>, bool, &rhwp_wrap::NoteShape)> =
            changes.iter().zip(&shapes).map(|((section, endnote, _), shape)| (*section, *endnote, shape)).collect();
        document.set_note_shapes(&changes).map(|applied| applied.changed).map_err(edit_error)
    }

    fn page_border_setting(&self, document: &Document, section: usize) -> Option<crate::PageBorderSetting> {
        document.page_border_setting(section).ok().map(|setting| page_border_setting_from_wrap(&setting))
    }

    fn set_page_border_setting(
        &self, document: &mut Document, section: Option<usize>, setting: &crate::PageBorderSetting,
    ) -> Result<bool, DocumentError> {
        document.set_page_border_setting(section, &page_border_setting_to_wrap(setting)).map(|applied| applied.changed).map_err(edit_error)
    }

    fn body_hyperlinks(&self, document: &Document, paragraph: Paragraph) -> Result<Vec<(std::ops::Range<usize>, String)>, DocumentError> {
        let paragraph = engine_position(TextPosition { paragraph, byte: 0 }).paragraph;
        Ok(document.body_hyperlinks(paragraph))
    }

    fn restyle_hyperlinks(&self, document: &mut Document, ranges: &[TextRange], look: crate::HyperlinkLook) -> Result<(), DocumentError> {
        let ranges: Vec<rhwp_wrap::TextRange> = ranges.iter().map(|range| rhwp_wrap::TextRange {
            paragraph: engine_position(TextPosition { paragraph: range.paragraph, byte: 0 }).paragraph, bytes: range.bytes.clone(),
        }).collect();
        document.restyle_hyperlinks(&ranges, look.text, look.underline, look.shade).map(|_| ()).map_err(edit_error)
    }

    fn insert_hyperlink_with_look(
        &self, document: &mut Document, range: TextRange, uri: &str, look: crate::HyperlinkLook,
    ) -> Result<(), DocumentError> {
        let range = rhwp_wrap::TextRange { paragraph: engine_position(TextPosition { paragraph: range.paragraph, byte: 0 }).paragraph, bytes: range.bytes };
        document.insert_hyperlink_with_look(range, uri, look.text, look.underline, look.shade).map(|_| ()).map_err(edit_error)
    }

    fn make_manuscript(&self, document: &mut Document, columns: u16, rows: u16, cell: PageLength, color: [u8; 3]) -> Result<(), DocumentError> {
        document.apply(DocumentEdit::MakeManuscript { columns, rows, cell: rhwp_wrap::PageLength(cell.0), color })
            .map(|_| ())
            .map_err(edit_error)
    }

    fn insert_proof_mark(&self, document: &mut Document, range: TextRange, kind: u8, text: &str) -> Result<(), DocumentError> {
        let range = rhwp_wrap::TextRange { paragraph: engine_position(TextPosition { paragraph: range.paragraph, byte: 0 }).paragraph, bytes: range.bytes };
        document.apply(DocumentEdit::InsertProofMark { range, kind, text })
            .map(|_| ())
            .map_err(edit_error)
    }

    fn body_proof_marks(&self, document: &Document, paragraph: Paragraph) -> Vec<(std::ops::Range<usize>, u8, String)> {
        document.body_proof_marks(engine_position(TextPosition { paragraph, byte: 0 }).paragraph)
    }

    fn track_status(&self, document: &Document) -> crate::tracked_changes::TrackStatus {
        tracking::status(document)
    }

    fn record_tracked_edit(&self, document: &mut Document, checkpoint: &DocumentCheckpoint) -> Result<(), DocumentError> {
        tracking::record(document, checkpoint)
    }

    fn set_tracking(&self, document: &mut Document, on: bool) -> Result<(), DocumentError> {
        document.set_tracking(on);
        Ok(())
    }

    fn set_track_view(&self, document: &mut Document, view: crate::tracked_changes::TrackView) -> Result<(), DocumentError> {
        tracking::set_view(document, view)
    }

    fn set_track_password(&self, document: &mut Document, password: Option<&str>) -> Result<(), DocumentError> {
        document.set_tracking_password(password).map_err(edit_error)
    }

    fn track_password_matches(&self, document: &Document, password: &str) -> bool {
        document.tracking_password_matches(password)
    }

    fn resolve_tracked(&self, document: &mut Document, choice: &crate::tracked_changes::TrackChoice, apply: bool) -> Result<bool, DocumentError> {
        tracking::resolve(document, choice, apply)
    }

    fn tracked_changes(&self, document: &Document) -> Vec<crate::tracked_changes::TrackedChange> {
        tracking::changes(document)
    }

    fn past_tracked_deletion(&self, document: &Document, at: DocumentSourceLocation, byte: usize, back: bool) -> Option<usize> {
        match at {
            DocumentSourceLocation::Body(paragraph) => document.past_tracked_deletion(
                rhwp_wrap::TextPosition { paragraph: body_paragraph(paragraph), byte }, back),
            DocumentSourceLocation::Cell(paragraph) => document.past_tracked_cell_deletion(
                rhwp_wrap::CellTextPosition { paragraph: engine_cell(paragraph), byte }, back),
        }
    }

    fn document_differences(&self, old: &Document, new: &Document) -> Vec<crate::tracked_changes::DocumentDifference> {
        tracking::differences(old, new)
    }

    fn place_boxes(&self, document: &Document, place: &[usize], start: usize, end: usize) -> Vec<crate::tracked_changes::LineBox> {
        tracking::line_boxes(document.place_boxes(place, start, end))
    }

    fn kept_versions(&self, document: &Document) -> Vec<crate::tracked_changes::KeptVersion> {
        tracking::versions(document)
    }

    fn keep_version(&self, document: &mut Document, version: &crate::tracked_changes::KeptVersion, format: DocumentFormat) -> Result<(), DocumentError> {
        tracking::keep_version(document, version, format)
    }

    fn remove_version(&self, document: &mut Document, number: u32) -> Result<bool, DocumentError> {
        Ok(document.remove_version(number))
    }

    fn set_version_auto_save(&self, document: &mut Document, on: bool) -> Result<bool, DocumentError> {
        Ok(document.set_version_auto_save(on))
    }

    fn version_bytes(&self, document: &Document, number: u32) -> Result<Vec<u8>, DocumentError> {
        document.version_bytes(number).ok_or(DocumentError::HistoryUnavailable)
    }

    fn form_marks(&self, document: &Document, page: u32) -> Vec<([f32; 4], u8, String, bool)> {
        document.form_marks(page).into_iter().map(|mark| {
            let b = mark.bounds;
            ([b.x as f32, b.y as f32, b.width as f32, b.height as f32], mark.kind, mark.label, mark.checked)
        }).collect()
    }

    fn prepare_plain_rectangle_cut(&self, document: &Document, owner: BodyObjectAddress)
        -> Result<PlainRectangleFragment, DocumentError>
    {
        document.prepare_plain_rectangle_cut(engine_body_object(owner)).map(PlainRectangleFragment).map_err(edit_error)
    }

    fn remove_plain_rectangle_for_cut(&self, document: &mut Document, owner: BodyObjectAddress, fragment: &PlainRectangleFragment)
        -> Result<TextPosition, DocumentError>
    {
        let at = document.remove_plain_rectangle_for_cut(engine_body_object(owner), &fragment.0).map_err(edit_error)?;
        Ok(TextPosition { paragraph: owner.anchor, byte: at.byte })
    }

    fn extract_plain_rectangle_fragment(&self, document: &Document, owner: BodyObjectAddress)
        -> Result<PlainRectangleFragment, DocumentError>
    {
        document.extract_plain_rectangle_fragment(engine_body_object(owner)).map(PlainRectangleFragment).map_err(edit_error)
    }

    fn insert_plain_rectangle_fragment(&self, document: &mut Document, at: TextPosition, fragment: &PlainRectangleFragment)
        -> Result<(), DocumentError>
    {
        document.insert_plain_rectangle_fragment(engine_position(at), &fragment.0).map(|_| ()).map_err(edit_error)
    }

    fn extract_plain_table_fragment(&self, document: &Document, table: TableAddress)
        -> Result<PlainTableFragment, DocumentError>
    {
        document.extract_plain_table_fragment(engine_table(table)).map(PlainTableFragment).map_err(edit_error)
    }

    fn prepare_plain_table_cut(&self, document: &Document, table: TableAddress)
        -> Result<PlainTableFragment, DocumentError>
    {
        document.prepare_plain_table_cut(engine_table(table)).map(PlainTableFragment).map_err(edit_error)
    }

    fn remove_plain_table_for_cut(&self, document: &mut Document, table: TableAddress, fragment: &PlainTableFragment)
        -> Result<TextPosition, DocumentError>
    {
        let at = document.remove_plain_table_for_cut(engine_table(table), &fragment.0).map_err(edit_error)?;
        Ok(TextPosition { paragraph: table.anchor, byte: at.byte })
    }

    fn insert_plain_table_fragment(&self, document: &mut Document, at: TextPosition, fragment: &PlainTableFragment)
        -> Result<(), DocumentError>
    {
        document.insert_plain_table_fragment(engine_position(at), &fragment.0).map(|_| ()).map_err(edit_error)
    }

    fn insert_table_with_width(
        &self,
        document: &mut Document,
        at: TextPosition,
        rows: u16,
        columns: u16,
        width: PageLength,
    ) -> Result<(TableAddress, TableDimensions, PageLength), DocumentError> {
        use rhwp_wrap::TableCreationError;

        let created = document.insert_table_with_width(engine_position(at), rows, columns, rhwp_wrap::PageLength(width.0))
            .map_err(|error| match error {
                TableCreationError::InvalidWidth => DocumentError::InvalidTableWidth,
                TableCreationError::WouldChangeLayout => DocumentError::TableCreationWouldChangeLayout,
                TableCreationError::Edit(error) => edit_error(error),
            })?;
        let dimensions = TableDimensions { rows: created.rows, columns: created.columns };
        Ok((app_table(created.table), dimensions, PageLength(created.width.0)))
    }

    fn insert_table_with_layout(
        &self, document: &mut Document, at: TextPosition, rows: u16, columns: u16, width: PageLength,
        height: Option<PageLength>, placement: crate::TablePlacement,
    ) -> Result<(TableAddress, TableDimensions, PageLength), DocumentError> {
        use rhwp_wrap::TableCreationError;

        let layout = rhwp_wrap::TableCreationLayout { height: height.map(|height| rhwp_wrap::PageLength(height.0)), treat_as_char: placement.treat_as_char, position: placement.position, text_flow: placement.text_flow };
        let created = document.insert_table_with_layout(engine_position(at), rows, columns, rhwp_wrap::PageLength(width.0), layout)
            .map_err(|error| match error {
                TableCreationError::InvalidWidth => DocumentError::InvalidTableWidth,
                TableCreationError::WouldChangeLayout => DocumentError::TableCreationWouldChangeLayout,
                TableCreationError::Edit(error) => edit_error(error),
            })?;
        let dimensions = TableDimensions { rows: created.rows, columns: created.columns };
        Ok((app_table(created.table), dimensions, PageLength(created.width.0)))
    }

    fn convert_tabular_text(
        &self, document: &mut Document, start: TextPosition, end: TextPosition, delimiter: &crate::TableDelimiter,
        keep_delimiter: bool,
    ) -> Result<(), DocumentError> {
        document.apply(DocumentEdit::ConvertDelimitedText {
            start: engine_position(start), end: engine_position(end), delimiter: engine_table_delimiter(delimiter),
            keep_delimiter,
        })
            .map(|_| ()).map_err(edit_error)
    }

    fn convert_table_to_text(&self, document: &mut Document, table: TableAddress, delimiter: &crate::TableDelimiter) -> Result<TextPosition, DocumentError> {
        let applied = document.apply(DocumentEdit::ConvertTableToDelimitedText {
            table: engine_table(table), delimiter: engine_table_delimiter(delimiter),
        }).map_err(edit_error)?;
        Ok(applied.insertion_end.map_or(TextPosition { paragraph: table.anchor, byte: 0 }, app_position))
    }

    fn tables(&self, document: &Document, anchor: Paragraph) -> Result<Vec<TableAddress>, DocumentError> {
        let addresses = document.tables_in_paragraph(body_paragraph(anchor)).map_err(read_error)?;
        Ok(addresses.into_iter().map(app_table).collect())
    }

    fn make_body_png_inline(
        &self, document: &mut Document, owner: BodyObjectAddress,
    ) -> Result<bool, DocumentError> {
        document.make_body_png_inline(picture_address(owner)).map_err(picture_error)
    }

    fn floating_png_placement(
        &self, document: &Document, owner: BodyObjectAddress,
    ) -> Result<crate::floating_picture_editing::FloatingPicturePlacement, DocumentError> {
        let placement = document.floating_png_placement(picture_address(owner)).map_err(picture_error)?;
        Ok(crate::floating_picture_editing::FloatingPicturePlacement {
            horizontal_offset: placement.horizontal_offset,
            vertical_offset: placement.vertical_offset,
            z_order: placement.z_order,
            over_text: placement.over_text,
        })
    }

    fn edit_floating_png(
        &self, document: &mut Document, owner: BodyObjectAddress,
        edit: crate::floating_picture_editing::FloatingPictureEdit,
    ) -> Result<bool, DocumentError> {
        use crate::floating_picture_editing::FloatingPictureEdit as Edit;
        let address = picture_address(owner);
        let order = match edit {
            Edit::Move(dx, dy) => return document.move_floating_png(address, dx, dy).map_err(picture_error),
            Edit::OverText(over) => return document.set_floating_png_over_text(address, over).map_err(picture_error),
            Edit::Forward => rhwp_wrap::ObjectOrder::Forward,
            Edit::Backward => rhwp_wrap::ObjectOrder::Backward,
            Edit::Front => rhwp_wrap::ObjectOrder::Front,
            Edit::Back => rhwp_wrap::ObjectOrder::Back,
        };
        document.reorder_floating_png(address, order).map_err(picture_error)
    }

    fn rectangle_size(
        &self, document: &Document, page: u32, owner: BodyObjectAddress,
    ) -> Result<(PageLength, PageLength), DocumentError> {
        let end = page.checked_add(1).ok_or(DocumentError::InvalidPageRange)?;
        let owner = engine_body_object(owner);
        let layout = document.layout(PageRange(page..end)).map_err(layout_error)?;
        if layout.pages.first().and_then(|page| page.basic_rectangle).map(|shape| shape.owner) != Some(owner) {
            return Err(DocumentError::Unsupported);
        }
        let object = document.body_objects(owner.anchor)
            .and_then(|items| items.into_iter().find(|item| item.address == owner))
            .ok_or(DocumentError::Unsupported)?;
        Ok((PageLength(object.width.0), PageLength(object.height.0)))
    }

    fn resize_rectangle(
        &self, document: &mut Document, selection: crate::RectangleSelection, size: (PageLength, PageLength),
    ) -> Result<bool, DocumentError> {
        if self.rectangle_size(document, selection.page, selection.owner).ok() != Some(selection.size) {
            return Err(DocumentError::StaleVersion);
        }
        let size_for_engine = |(width, height): (PageLength, PageLength)| {
            (rhwp_wrap::PageLength(width.0), rhwp_wrap::PageLength(height.0))
        };
        document.resize_body_rectangle(
            engine_body_object(selection.owner), size_for_engine(selection.size), size_for_engine(size),
        ).map_err(edit_error)
    }

    fn resize_rectangle_axis(
        &self, document: &mut Document, selection: crate::RectangleSelection,
        axis: crate::RectangleAxis, extent: PageLength,
    ) -> Result<bool, DocumentError> {
        if self.rectangle_size(document, selection.page, selection.owner).ok() != Some(selection.size) {
            return Err(DocumentError::StaleVersion);
        }
        let (width, height) = selection.size;
        let axis = match axis {
            crate::RectangleAxis::Width => rhwp_wrap::RectangleResizeAxis::Width,
            crate::RectangleAxis::Height => rhwp_wrap::RectangleResizeAxis::Height,
        };
        document.resize_body_rectangle_axis(
            engine_body_object(selection.owner),
            (rhwp_wrap::PageLength(width.0), rhwp_wrap::PageLength(height.0)),
            axis, rhwp_wrap::PageLength(extent.0),
        ).map_err(edit_error)
    }

    fn inline_png_size(
        &self, document: &Document, owner: BodyObjectAddress,
    ) -> Result<(PageLength, PageLength), DocumentError> {
        let address = picture_address(owner);
        let (inline, width, height) = match document.body_png_picture(address) {
            Ok(picture) => (picture.inline, picture.width, picture.height),
            // NR-23 4차: an inline JPEG, BMP or TIFF that the preview now shows has the same size contract.
            Err(rhwp_wrap::PictureError::InvalidPng) => {
                let image = document.body_picture_image(address).map_err(picture_error)?;
                (image.inline, image.width, image.height)
            }
            Err(error) => return Err(picture_error(error)),
        };
        if !inline {
            return Err(DocumentError::Unsupported);
        }
        Ok((PageLength(width.0), PageLength(height.0)))
    }

    fn resize_inline_png(
        &self, document: &mut Document, owner: BodyObjectAddress, size: (PageLength, PageLength),
    ) -> Result<bool, DocumentError> {
        let previous = self.inline_png_size(document, owner)?;
        if previous == size {
            return Ok(false);
        }
        let address = picture_address(owner);
        let (width, height) = (rhwp_wrap::PageLength(size.0.0), rhwp_wrap::PageLength(size.1.0));
        if document.body_png_picture(address).is_ok() {
            document.resize_inline_png(address, width, height)
        } else {
            document.resize_inline_picture(address, width, height)
        }.map_err(picture_error)?;
        Ok(true)
    }

    fn inline_png_for_cut(&self, document: &Document, owner: BodyObjectAddress) -> Result<Vec<u8>, DocumentError> {
        document.inline_png_for_cut(picture_address(owner)).map_err(picture_error)
    }

    fn remove_cut_inline_png(
        &self, document: &mut Document, owner: BodyObjectAddress, png: &[u8],
    ) -> Result<TextPosition, DocumentError> {
        let at = document.remove_cut_inline_png(picture_address(owner), png).map_err(picture_error)?;
        Ok(TextPosition { paragraph: Paragraph { section: at.paragraph.section, index: at.paragraph.paragraph }, byte: at.byte })
    }

    fn insert_equation_in(&self, document: &mut Document, place: &crate::CommentParagraph, byte: usize, script: &str) -> Result<usize, DocumentError> {
        document.insert_equation_in(&engine_comment_paragraph(place), byte, script).map_err(edit_error)
    }

    fn set_equation_script(&self, document: &mut Document, path: &crate::ObjectPath, script: Option<&str>) -> Result<bool, DocumentError> {
        document.set_equation_script(&page_drawings::engine_path(path), script).map_err(edit_error)
    }

    fn equation_script(&self, document: &Document, path: &crate::ObjectPath) -> Option<String> {
        document.equation_script(&page_drawings::engine_path(path)).map(str::to_owned)
    }

    fn insert_drawn_content(
        &self, document: &mut Document, place: &crate::CommentParagraph, byte: usize, content: &DrawnContent, width: u32, height: u32,
    ) -> Result<usize, DocumentError> {
        let size = (rhwp_wrap::PageLength(width), rhwp_wrap::PageLength(height));
        document.insert_drawn_content(&engine_comment_paragraph(place), byte, content, size.0, size.1).map_err(edit_error)
    }

    fn drawn_content(&self, document: &Document, path: &crate::ObjectPath) -> Option<DrawnContent> {
        document.drawn_content(&page_drawings::engine_path(path))
    }

    fn set_drawn_content(&self, document: &mut Document, path: &crate::ObjectPath, content: &DrawnContent) -> Result<bool, DocumentError> {
        document.set_drawn_content(&page_drawings::engine_path(path), content).map_err(edit_error)
    }

    fn cells_text(&self, document: &Document, at: &crate::cell_looks::CellsRange) -> Result<Vec<Vec<String>>, DocumentError> {
        cell_looks::cells_text(document, at)
    }

    fn equations_at(&self, document: &Document, place: &crate::CommentParagraph, byte: usize) -> Vec<crate::ObjectPath> {
        document.equations_at(&engine_comment_paragraph(place), byte).iter().map(page_drawings::app_path).collect()
    }

    fn insert_clipboard_equation(
        &self, document: &mut Document, at: TextPosition, format: DocumentFormat, script: &str,
    ) -> Result<(), DocumentError> {
        let format = match format {
            DocumentFormat::Hwp => rhwp_wrap::DocumentFormat::Hwp,
            DocumentFormat::Hwpx => rhwp_wrap::DocumentFormat::Hwpx,
        };
        document.insert_clipboard_equation(engine_position(at), format, script).map_err(edit_error)
    }

    fn insert_inline_png(
        &self, document: &mut Document, at: TextPosition, width: PageLength, height: PageLength, png: &[u8],
    ) -> Result<(), DocumentError> {
        document.insert_inline_png(engine_position(at), rhwp_wrap::PageLength(width.0), rhwp_wrap::PageLength(height.0), png)
            .map(|_| ())
            .map_err(picture_error)
    }

    fn body_notes(&self, document: &Document, anchor: Paragraph) -> Result<Vec<BodyNoteAddress>, DocumentError> {
        Ok(document.body_notes(body_paragraph(anchor)).map_err(note_error)?.into_iter().map(|address| {
            BodyNoteAddress {
                anchor,
                control: address.control,
                paragraph: address.paragraph,
                kind: match address.kind {
                    rhwp_wrap::BodyNoteKind::Footnote => BodyNoteKind::Footnote,
                    rhwp_wrap::BodyNoteKind::Endnote => BodyNoteKind::Endnote,
                },
            }
        }).collect())
    }

    fn body_note_text<'a>(&self, document: &'a Document, address: BodyNoteAddress) -> Result<&'a str, DocumentError> {
        document.body_note_text(engine_note(address)).map_err(note_error)
    }

    fn body_note_view_text<'a>(&self, document: &'a Document, address: BodyNoteAddress) -> Result<&'a str, DocumentError> {
        document.body_note_view_text(engine_note(address)).map_err(note_error)
    }

    fn add_body_note(&self, document: &mut Document, at: TextPosition, kind: BodyNoteKind) -> Result<BodyNoteAddress, DocumentError> {
        let address = document.add_body_note(engine_position(at), engine_note_kind(kind)).map_err(note_error)?;
        Ok(BodyNoteAddress { anchor: at.paragraph, control: address.control, paragraph: address.paragraph, kind })
    }

    fn cell_notes(&self, document: &Document, paragraph: CellParagraph) -> Vec<(usize, BodyNoteKind)> {
        document.cell_notes(engine_cell(paragraph)).into_iter().map(|(byte, kind)| (byte, match kind {
            rhwp_wrap::BodyNoteKind::Footnote => BodyNoteKind::Footnote,
            rhwp_wrap::BodyNoteKind::Endnote => BodyNoteKind::Endnote,
        })).collect()
    }

    fn add_cell_note(&self, document: &mut Document, at: crate::CellTextPosition, kind: BodyNoteKind) -> Result<(), DocumentError> {
        let at = rhwp_wrap::CellTextPosition { paragraph: engine_cell(at.paragraph), byte: at.byte };
        document.add_cell_note(at, engine_note_kind(kind)).map(|_| ()).map_err(edit_error)
    }

    fn type_after_cell_note(&self, document: &mut Document, at: crate::CellTextPosition, text: &str) -> Result<crate::CellTextPosition, DocumentError> {
        let engine_at = rhwp_wrap::CellTextPosition { paragraph: engine_cell(at.paragraph), byte: at.byte };
        document.type_after_cell_note(engine_at, text)
            .map(|caret| crate::CellTextPosition { paragraph: at.paragraph, byte: caret.byte })
            .map_err(edit_error)
    }

    fn cell_note_caret_sides(&self, document: &Document, at: crate::CellTextPosition) -> Option<(BodyCaretRect, BodyCaretRect)> {
        let engine_at = rhwp_wrap::CellTextPosition { paragraph: engine_cell(at.paragraph), byte: at.byte };
        document.cell_note_caret_sides(engine_at).map(|(before, after)| (app_caret(before), app_caret(after)))
    }

    fn delete_cell_note(&self, document: &mut Document, at: crate::CellTextPosition) -> Result<(), DocumentError> {
        let at = rhwp_wrap::CellTextPosition { paragraph: engine_cell(at.paragraph), byte: at.byte };
        document.delete_cell_note(at).map_err(edit_error)
    }

    fn cell_note_text(&self, document: &Document, at: crate::CellTextPosition) -> Result<String, DocumentError> {
        let at = rhwp_wrap::CellTextPosition { paragraph: engine_cell(at.paragraph), byte: at.byte };
        document.cell_note_text(at).map_err(edit_error)
    }

    fn replace_cell_note_text(
        &self, document: &mut Document, at: crate::CellTextPosition, bytes: std::ops::Range<usize>, replacement: &str,
    ) -> Result<(), DocumentError> {
        let at = rhwp_wrap::CellTextPosition { paragraph: engine_cell(at.paragraph), byte: at.byte };
        document.replace_cell_note_text(at, bytes, replacement).map_err(edit_error)
    }

    fn nested_cell_notes(&self, document: &Document, address: &crate::NestedCellAddress) -> Vec<(usize, BodyNoteKind)> {
        document.nested_cell_notes(&engine_nested_cell(address)).into_iter().map(|(byte, kind)| (byte, match kind {
            rhwp_wrap::BodyNoteKind::Footnote => BodyNoteKind::Footnote,
            rhwp_wrap::BodyNoteKind::Endnote => BodyNoteKind::Endnote,
        })).collect()
    }

    fn add_nested_cell_note(
        &self, document: &mut Document, address: &crate::NestedCellAddress, at: usize, kind: BodyNoteKind, after_overlap: bool,
    ) -> Result<usize, DocumentError> {
        document.add_nested_cell_note_beside(&engine_nested_cell(address), at, engine_note_kind(kind), after_overlap).map_err(edit_error)
    }

    fn type_after_nested_cell_note(
        &self, document: &mut Document, address: &crate::NestedCellAddress, at: usize, text: &str,
    ) -> Result<usize, DocumentError> {
        document.type_after_nested_cell_note(&engine_nested_cell(address), at, text).map_err(edit_error)
    }

    fn nested_cell_note_text(&self, document: &Document, address: &crate::NestedCellAddress, at: usize) -> Result<String, DocumentError> {
        document.nested_cell_note_text(&engine_nested_cell(address), at).map_err(edit_error)
    }

    fn replace_nested_cell_note_text(
        &self, document: &mut Document, address: &crate::NestedCellAddress, at: usize, bytes: std::ops::Range<usize>, replacement: &str,
    ) -> Result<(), DocumentError> {
        document.replace_nested_cell_note_text(&engine_nested_cell(address), at, bytes, replacement).map_err(edit_error)
    }

    fn delete_nested_cell_note(&self, document: &mut Document, address: &crate::NestedCellAddress, at: usize) -> Result<(), DocumentError> {
        document.delete_nested_cell_note(&engine_nested_cell(address), at).map_err(edit_error)
    }

    fn split_nested_cell_paragraph(
        &self, document: &mut Document, address: &crate::NestedCellAddress, bytes: std::ops::Range<usize>, after_mark: bool,
    ) -> Result<(), DocumentError> {
        document.split_nested_cell_paragraph_over(&engine_nested_cell(address), bytes, after_mark).map(drop).map_err(edit_error)
    }

    fn note_mark_caret_sides(&self, document: &Document, caret: BodyCaretRect) -> Option<(BodyCaretRect, BodyCaretRect)> {
        let engine = engine_caret(caret);
        document.note_mark_caret_sides(engine).map(|(before, after)| (app_caret(before), app_caret(after)))
    }

    fn type_nested_cell_text_after_marks(
        &self, document: &mut Document, address: &crate::NestedCellAddress, bytes: Range<usize>, replacement: &str,
    ) -> Result<(usize, bool), DocumentError> {
        let before = document.nested_cell_text(&engine_nested_cell(address)).map_err(edit_error)?.to_owned();
        let caret = document.type_nested_cell_text_after_marks(&engine_nested_cell(address), bytes, replacement).map_err(edit_error)?;
        let changed = document.nested_cell_text(&engine_nested_cell(address)).map_err(edit_error)? != before;
        Ok((caret, changed))
    }

    fn adjacent_body_note(&self, document: &Document, from: BodyNoteAddress, forward: bool) -> Result<Option<BodyNoteAddress>, DocumentError> {
        Ok(document.adjacent_body_note(engine_note(from), forward).map_err(note_error)?.map(|address| BodyNoteAddress {
            anchor: Paragraph { section: address.anchor.section, index: address.anchor.paragraph },
            control: address.control,
            paragraph: address.paragraph,
            kind: from.kind,
        }))
    }

    fn page_direct_footnote_style_alignment(
        &self, document: &Document, page: u32, style: u8,
    ) -> Result<crate::note_editing::FootnoteStyleAlignment, DocumentError> {
        let (address, marker, shape, alignment) = document.page_direct_footnote_style_alignment(page, style)
            .map_err(edit_error)?;
        Ok(crate::note_editing::FootnoteStyleAlignment {
            address: BodyNoteAddress {
                anchor: Paragraph { section: address.anchor.section, index: address.anchor.paragraph },
                control: address.control,
                paragraph: address.paragraph,
                kind: BodyNoteKind::Footnote,
            },
            marker: app_position(marker),
            style, shape,
            alignment: app_paragraph_alignment(alignment),
        })
    }

    fn set_direct_footnote_style_alignment(
        &self, document: &mut Document, target: crate::note_editing::FootnoteStyleAlignment, value: ParagraphAlignment,
    ) -> Result<bool, DocumentError> {
        document.set_direct_footnote_style_alignment(engine_note(target.address), engine_position(target.marker),
            target.style, target.shape, engine_paragraph_alignment(value)).map_err(edit_error)
    }

    fn body_note_return_position(&self, document: &Document, address: BodyNoteAddress) -> Result<TextPosition, DocumentError> {
        let position = document.body_note_return_position(engine_note(address)).map_err(note_error)?;
        Ok(TextPosition { paragraph: address.anchor, byte: position.byte })
    }

    fn replace_body_note_text(
        &self, document: &mut Document, address: BodyNoteAddress, bytes: Range<usize>, replacement: &str,
    ) -> Result<(usize, TextPosition, bool), DocumentError> {
        let applied = document.replace_body_note_text(engine_note(address), bytes, replacement).map_err(note_error)?;
        let return_to = TextPosition { paragraph: address.anchor, byte: applied.return_to.byte };
        Ok((applied.caret_byte, return_to, applied.changed))
    }

    fn replace_body_note_characters(
        &self, document: &mut Document, address: BodyNoteAddress, text: &str,
    ) -> Result<bool, DocumentError> {
        document.replace_body_note_characters(engine_note(address), text).map_err(note_error)
    }

    fn cell_input_field<'a>(&self, document: &'a Document, address: crate::field_editing::CellInputFieldAddress) -> Result<crate::field_editing::CellInputField<'a>, DocumentError> {
        let field = document.cell_input_field(rhwp_wrap::CellInputFieldAddress {
            paragraph: engine_cell(address.paragraph),
            control: address.control,
            field_id: address.field_id,
        }).ok_or(DocumentError::Unsupported)?;
        Ok(crate::field_editing::CellInputField { address, bytes: field.bytes, value: field.value })
    }

    fn control_marks(&self, document: &Document) -> Vec<(TextPosition, &'static str)> {
        document.control_marks().into_iter().map(|(at, name)| {
            (TextPosition { paragraph: Paragraph { section: at.paragraph.section, index: at.paragraph.paragraph }, byte: at.byte }, name)
        }).collect()
    }

    fn empty_field_guides(&self, document: &Document) -> Vec<(TextPosition, String)> {
        document.empty_field_guides().into_iter().map(|(at, guide)| {
            (TextPosition { paragraph: Paragraph { section: at.paragraph.section, index: at.paragraph.paragraph }, byte: at.byte }, guide)
        }).collect()
    }

    fn empty_cell_field_guides(&self, document: &Document) -> Vec<(CellTextPosition, String)> {
        document.empty_cell_field_guides().into_iter().map(|(at, guide)| {
            (CellTextPosition { paragraph: app_cell(at.paragraph), byte: at.byte }, guide)
        }).collect()
    }

    fn body_fields(&self, document: &Document) -> Result<Vec<BodyField>, DocumentError> {
        Ok(document.body_fields().map_err(body_field_error)?.into_iter().map(|field| {
            let anchor = Paragraph { section: field.address.anchor.section, index: field.address.anchor.paragraph };
            BodyField {
                address: BodyFieldAddress { anchor, control: field.address.control, field_id: field.address.field_id },
                range: TextRange { paragraph: anchor, bytes: field.range.bytes },
                name: field.name,
                value: field.value,
            }
        }).collect())
    }

    fn body_field_view_text<'a>(&self, document: &'a Document, address: BodyFieldAddress) -> Result<&'a str, DocumentError> {
        document.body_field_view_text(rhwp_wrap::BodyFieldAddress {
            anchor: body_paragraph(address.anchor), control: address.control, field_id: address.field_id,
        }).map_err(body_field_error)
    }

    fn replace_body_field_value(
        &self, document: &mut Document, address: BodyFieldAddress, value: &str,
    ) -> Result<bool, DocumentError> {
        let address = rhwp_wrap::BodyFieldAddress {
            anchor: body_paragraph(address.anchor), control: address.control, field_id: address.field_id,
        };
        document.replace_body_field_value(address, value).map_err(body_field_error)
    }

    fn body_bookmarks(&self, document: &Document) -> Result<Vec<BodyBookmark>, DocumentError> {
        Ok(document.body_bookmarks().map_err(bookmark_error)?.into_iter().map(|bookmark| {
            let address = app_bookmark(bookmark.address);
            BodyBookmark {
                address,
                position: TextPosition { paragraph: address.anchor, byte: bookmark.position.byte },
                name: bookmark.name,
            }
        }).collect())
    }

    fn link_places(&self, document: &Document, editable: bool) -> Result<crate::bookmark_editing::LinkPlaces, DocumentError> {
        Ok(app_link_places(document.link_places(editable)))
    }

    fn link_places_in_file(&self, bytes: &[u8]) -> Result<crate::bookmark_editing::LinkPlaces, DocumentError> {
        // Only read: the file is not registered as a document and nothing is refreshed.
        let document = rhwp_wrap::open_document(bytes).map_err(open_error)?;
        Ok(app_link_places(document.link_places(false)))
    }

    fn link_place_position(&self, document: &Document, target_type: u32, mark: &str) -> Result<Option<TextPosition>, DocumentError> {
        Ok(document.link_place_position(target_type, mark).map(app_position))
    }

    fn body_hyperlink_target_types(&self, document: &Document, paragraph: Paragraph) -> Result<Vec<(std::ops::Range<usize>, u32)>, DocumentError> {
        Ok(document.body_hyperlink_target_types(body_paragraph(paragraph)))
    }

    fn body_hyperlink_opens(&self, document: &Document, paragraph: Paragraph) -> Result<Vec<(std::ops::Range<usize>, u32)>, DocumentError> {
        Ok(document.body_hyperlink_opens(body_paragraph(paragraph)))
    }

    fn add_body_bookmark(&self, document: &mut Document, at: TextPosition, name: &str) -> Result<BodyBookmarkAddress, DocumentError> {
        document.add_body_bookmark(engine_position(at), name).map(app_bookmark).map_err(bookmark_error)
    }

    fn rename_body_bookmark(&self, document: &mut Document, address: BodyBookmarkAddress, name: &str) -> Result<bool, DocumentError> {
        document.rename_body_bookmark(engine_bookmark(address), name).map_err(bookmark_error)
    }

    fn delete_body_bookmark(&self, document: &mut Document, address: BodyBookmarkAddress) -> Result<(), DocumentError> {
        document.delete_body_bookmark(engine_bookmark(address)).map_err(bookmark_error)
    }

    fn annotations(&self, document: &Document) -> crate::annotations::Annotations {
        annotation_calls::annotations(document)
    }

    fn page_annotations(&self, document: &Document, page: u32) -> crate::annotations::PageAnnotations {
        annotation_calls::page_annotations(document, page)
    }

    fn form_font(&self, document: &Document, place: &crate::annotations::ControlPlace) -> Option<crate::annotations::FormFont> {
        annotation_calls::form_font(document, place)
    }

    fn edit_annotation(&self, document: &mut Document, edit: &crate::annotations::AnnotationEdit) -> Result<(), DocumentError> {
        annotation_calls::edit(document, edit)
    }

    fn body_memos(&self, document: &Document) -> Result<Vec<BodyMemo>, DocumentError> {
        Ok(document.body_memos().map_err(memo_error)?.into_iter().map(|memo| {
            let anchor = Paragraph { section: memo.address.anchor.section, index: memo.address.anchor.paragraph };
            BodyMemo {
                address: BodyMemoAddress { anchor, control: memo.address.control, field_id: memo.address.field_id },
                position: TextPosition { paragraph: anchor, byte: memo.position.byte },
                author: memo.author,
                text: memo.text,
            }
        }).collect())
    }

    fn update_body_memo(&self, document: &mut Document, address: BodyMemoAddress, text: &str) -> Result<bool, DocumentError> {
        document.update_body_memo(engine_memo(address), text).map_err(memo_error)
    }

    fn delete_body_memo(&self, document: &mut Document, address: BodyMemoAddress) -> Result<(), DocumentError> {
        document.delete_body_memo(engine_memo(address)).map_err(memo_error)
    }

    fn header_footers(&self, document: &Document, section: usize) -> Result<Vec<HeaderFooterAddress>, DocumentError> {
        document.section_header_footers(section).map_err(footer_error)
            .map(|addresses| addresses.into_iter().map(footer_address).collect())
    }

    fn page_header_footer(
        &self, document: &Document, page: u32, kind: HeaderFooterKind,
    ) -> Result<Option<HeaderFooterAddress>, DocumentError> {
        document.page_header_footer(page, engine_story_kind(kind))
            .map(|address| address.map(footer_address)).map_err(footer_error)
    }

    fn create_header_footer(
        &self, document: &mut Document, section: usize, kind: HeaderFooterKind, pages: HeaderFooterPages,
    ) -> Result<HeaderFooterAddress, DocumentError> {
        document.create_header_footer(section, engine_story_kind(kind), engine_story_pages(pages))
            .map(footer_address).map_err(footer_error)
    }

    fn create_header_footer_in(
        &self, document: &mut Document, anchor: Paragraph, kind: HeaderFooterKind, pages: HeaderFooterPages,
    ) -> Result<HeaderFooterAddress, DocumentError> {
        document.create_header_footer_in(body_paragraph(anchor), engine_story_kind(kind), engine_story_pages(pages))
            .map(footer_address).map_err(footer_error)
    }

    fn create_header_footer_from_template(
        &self, document: &mut Document, section: usize, kind: HeaderFooterKind, pages: HeaderFooterPages,
        template: HeaderFooterTemplate,
    ) -> Result<HeaderFooterAddress, DocumentError> {
        let template = match template {
            HeaderFooterTemplate::Empty => rhwp_wrap::HeaderFooterTemplate::Empty,
            HeaderFooterTemplate::PageNumberLeft => rhwp_wrap::HeaderFooterTemplate::PageNumberLeft,
            HeaderFooterTemplate::PageNumberCenter => rhwp_wrap::HeaderFooterTemplate::PageNumberCenter,
            HeaderFooterTemplate::PageNumberRight => rhwp_wrap::HeaderFooterTemplate::PageNumberRight,
            HeaderFooterTemplate::PageNumberAndFileName => rhwp_wrap::HeaderFooterTemplate::PageNumberAndFileName,
            HeaderFooterTemplate::FileNameAndPageNumber => rhwp_wrap::HeaderFooterTemplate::FileNameAndPageNumber,
        };
        document.create_header_footer_from_template(section, engine_story_kind(kind), engine_story_pages(pages), template)
            .map(footer_address).map_err(footer_error)
    }

    fn direct_page_header_footer(
        &self, document: &Document, page: u32, kind: HeaderFooterKind,
    ) -> Result<Option<HeaderFooterAddress>, DocumentError> {
        document.direct_page_header_footer(page, engine_story_kind(kind))
            .map(|address| address.map(footer_address)).map_err(footer_error)
    }

    fn delete_header_footer(&self, document: &mut Document, address: HeaderFooterAddress) -> Result<(), DocumentError> {
        document.delete_header_footer(engine_footer(address)).map_err(footer_error)
    }

    fn header_footer_alignment(&self, document: &Document, address: HeaderFooterAddress) -> Result<ParagraphAlignment, DocumentError> {
        document.header_footer_alignment(engine_footer(address)).map(app_paragraph_alignment).map_err(footer_error)
    }

    fn direct_odd_header_style_alignment(
        &self, document: &Document, address: HeaderFooterAddress, id: u8,
    ) -> Result<(u16, ParagraphAlignment), DocumentError> {
        document.direct_odd_header_style_alignment(engine_footer(address), id)
            .map(|(shape, value)| (shape, app_paragraph_alignment(value))).map_err(edit_error)
    }

    fn set_direct_odd_header_style_alignment(
        &self, document: &mut Document, address: HeaderFooterAddress, id: u8, shape: u16, value: ParagraphAlignment,
    ) -> Result<bool, DocumentError> {
        document.set_direct_odd_header_style_alignment(engine_footer(address), id, shape, engine_paragraph_alignment(value))
            .map_err(edit_error)
    }

    fn center_header_footer(&self, document: &mut Document, address: HeaderFooterAddress) -> Result<bool, DocumentError> {
        document.center_header_footer(engine_footer(address)).map_err(footer_error)
    }

    fn header_footer_bold(&self, document: &Document, address: HeaderFooterAddress) -> Result<bool, DocumentError> {
        document.header_footer_bold(engine_footer(address)).map_err(footer_error)
    }

    fn bold_header_footer(&self, document: &mut Document, address: HeaderFooterAddress) -> Result<bool, DocumentError> {
        document.bold_header_footer(engine_footer(address)).map_err(footer_error)
    }

    fn body_object_owners(
        &self, document: &Self::Document, anchor: Paragraph, story: BodyObjectStory,
    ) -> Result<Vec<BodyObjectAddress>, DocumentError> {
        let objects = document.body_objects(rhwp_wrap::BodyParagraph { section: anchor.section, paragraph: anchor.index })
            .ok_or(DocumentError::InvalidRange)?;
        Ok(objects.into_iter().filter_map(|object| {
            let matches = match story {
                BodyObjectStory::TextBox => object.kind == rhwp_wrap::BodyObjectKind::TextBox,
                BodyObjectStory::Caption => object.caption_paragraphs.is_some()
                    && matches!(object.kind, rhwp_wrap::BodyObjectKind::Table | rhwp_wrap::BodyObjectKind::Picture),
            };
            matches.then_some(BodyObjectAddress { anchor, control: object.address.control })
        }).collect())
    }

    fn body_object_text<'a>(
        &self, document: &'a Self::Document, owner: BodyObjectAddress, story: BodyObjectStory, paragraph: usize,
    ) -> Result<&'a str, DocumentError> {
        let owner = engine_body_object(owner);
        match story {
            BodyObjectStory::TextBox => document.body_text_box_text(owner, paragraph),
            BodyObjectStory::Caption => document.body_caption_text(owner, paragraph),
        }.map_err(edit_error)
    }

    fn replace_body_object_text(
        &self, document: &mut Self::Document, request: ReplaceBodyObjectText<'_>,
    ) -> Result<bool, DocumentError> {
        let owner = engine_body_object(request.owner);
        match request.story {
            BodyObjectStory::TextBox => document.replace_body_text_box_text(
                owner, request.paragraph, request.bytes, request.replacement,
            ),
            BodyObjectStory::Caption => document.replace_body_caption_text(
                owner, request.paragraph, request.bytes, request.replacement,
            ),
        }.map_err(edit_error)
    }

    fn cell_text_box_text<'a>(
        &self, document: &'a Self::Document, owner: crate::CellTextBoxAddress, paragraph: usize,
    ) -> Result<&'a str, DocumentError> {
        document.cell_text_box_text(engine_cell_text_box(owner), paragraph).map_err(edit_error)
    }

    fn replace_cell_text_box_text(
        &self, document: &mut Self::Document, owner: crate::CellTextBoxAddress, paragraph: usize,
        bytes: Range<usize>, replacement: &str,
    ) -> Result<bool, DocumentError> {
        document.replace_cell_text_box_text(engine_cell_text_box(owner), paragraph, bytes, replacement)
            .map_err(edit_error)
    }

    fn header_footer_text<'a>(&self, document: &'a Document, address: HeaderFooterAddress) -> Result<&'a str, DocumentError> {
        document.header_footer_text(engine_footer(address)).map_err(footer_error)
    }

    fn replace_header_footer_text(
        &self, document: &mut Document, address: HeaderFooterAddress, bytes: Range<usize>, replacement: &str,
    ) -> Result<bool, DocumentError> {
        document.replace_header_footer_text(engine_footer(address), bytes, replacement)
            .map_err(footer_error).map(|edit| edit.changed)
    }

    fn replace_header_footer_characters(
        &self, document: &mut Document, address: HeaderFooterAddress, text: &str,
    ) -> Result<bool, DocumentError> {
        document.replace_header_footer_characters(engine_footer(address), text).map_err(footer_error)
    }

    fn replace_single_line_header_footer_text(
        &self, document: &mut Document, address: HeaderFooterAddress, bytes: Range<usize>, replacement: &str,
    ) -> Result<bool, DocumentError> {
        document.replace_single_line_header_footer_text(engine_footer(address), bytes, replacement)
            .map_err(footer_error).map(|edit| edit.changed)
    }

    fn replace_header_footer_form_text(
        &self, document: &mut Document, page: u32, address: HeaderFooterAddress,
        paragraph: usize, bytes: Range<usize>, replacement: &str,
    ) -> Result<bool, DocumentError> {
        document.replace_header_footer_form_text(page, engine_footer(address), paragraph, bytes, replacement)
            .map_err(footer_error).map(|edit| edit.changed)
    }

    fn cell_paragraph<'a>(&self, document: &'a Document, address: CellParagraph) -> Result<&'a str, DocumentError> {
        document.cell_paragraph_text(engine_cell(address)).map_err(read_error)
    }

    fn merged_primary_paragraph<'a>(&self, document: &'a Document, target: CellParagraph) -> Result<&'a str, DocumentError> {
        document.merged_primary_paragraph(engine_cell(target)).map_err(edit_error)
    }

    fn replace_merged_primary_paragraph(
        &self, document: &mut Document, target: CellParagraph, original: &str, replacement: &str,
    ) -> Result<(), DocumentError> {
        document.replace_merged_primary_paragraph(engine_cell(target), original, replacement).map_err(edit_error)
    }

    fn find_merged_primary_field_tail(&self, document: &Document, target: CellParagraph, selected: &str)
        -> Result<std::ops::Range<usize>, DocumentError> {
        document.find_merged_primary_field_tail(engine_cell(target), selected).map_err(edit_error)
    }

    fn replace_merged_primary_field_tail(
        &self, document: &mut Document, range: CellTextRange, original: &str, replacement: &str,
    ) -> Result<(), DocumentError> {
        document.replace_merged_primary_field_tail(engine_cell(range.paragraph), range.bytes, original, replacement)
            .map_err(edit_error)
    }

    fn replace_cell_text(
        &self,
        document: &mut Document,
        range: CellTextRange,
        replacement: &str,
    ) -> Result<(CellTextPosition, bool), DocumentError> {
        let address = range.paragraph;
        let range = rhwp_wrap::CellTextRange { paragraph: engine_cell(address), bytes: range.bytes };
        let edit = document.replace_cell_text(range, replacement).map_err(edit_error)?;
        Ok((CellTextPosition { paragraph: address, byte: edit.caret.byte }, edit.changed))
    }

    fn replace_cell_text_after_marks(&self, document: &mut Document, range: CellTextRange, replacement: &str) -> Result<(CellTextPosition, bool), DocumentError> {
        let address = range.paragraph;
        let range = rhwp_wrap::CellTextRange { paragraph: engine_cell(address), bytes: range.bytes };
        let edit = document.replace_cell_text_after_marks(range, replacement).map_err(edit_error)?;
        Ok((CellTextPosition { paragraph: address, byte: edit.caret.byte }, edit.changed))
    }

    fn refresh_formulas_reading(&self, document: &mut Document, input: CellParagraph) -> Result<bool, DocumentError> {
        document.refresh_formulas_reading(engine_cell(input)).map_err(edit_error)
    }

    fn split_cell_paragraph(&self, document: &mut Document, at: CellTextPosition, after_ruby: bool) -> Result<CellTextPosition, DocumentError> {
        let position = rhwp_wrap::CellTextPosition { paragraph: engine_cell(at.paragraph), byte: at.byte };
        let caret = document.split_cell_paragraph(position, after_ruby).map_err(edit_error)?;
        Ok(CellTextPosition { paragraph: app_cell(caret.paragraph), byte: caret.byte })
    }

    fn replace_cell_span(
        &self, document: &mut Document, start: CellTextPosition, end: CellTextPosition, replacement: &str,
    ) -> Result<CellTextPosition, DocumentError> {
        let position = |at: CellTextPosition| rhwp_wrap::CellTextPosition { paragraph: engine_cell(at.paragraph), byte: at.byte };
        let edit = document.replace_cell_span(position(start), position(end), replacement).map_err(edit_error)?;
        Ok(CellTextPosition { paragraph: app_cell(edit.caret.paragraph), byte: edit.caret.byte })
    }

    fn encode(&self, document: &Document, format: DocumentFormat) -> Result<Vec<u8>, DocumentError> {
        let format = match format {
            DocumentFormat::Hwp => rhwp_wrap::DocumentFormat::Hwp,
            DocumentFormat::Hwpx => rhwp_wrap::DocumentFormat::Hwpx,
        };
        document.encode(format).map_err(encode_error)
    }

    fn layout(&self, document: &Document, pages: Range<u32>) -> Result<PageLayout, DocumentError> {
        let layout = document.layout(PageRange(pages)).map_err(layout_error)?;
        Ok(project_layout(layout))
    }

    fn project_table_cells(
        &self, document: &Document, pages: Range<u32>,
    ) -> Result<Vec<crate::model::TableCellPage>, DocumentError> {
        use crate::model::{
            ProjectedCellText, ProjectedTableCell, RightCaption, RightTextBox, TableCellPage, TableOwner, TableOwnerStep,
        };

        let owner = |anchor, ancestors: Vec<rhwp_wrap::TableOwnerStep>, control| TableOwner {
            anchor: app_paragraph(anchor),
            ancestors: ancestors.into_iter().map(|step| TableOwnerStep {
                control: step.control, cell: step.cell, paragraph: step.paragraph,
            }).collect(),
            control,
        };
        let projection = document.project_table_cells(PageRange(pages)).map_err(layout_error)?;
        Ok(projection.into_iter().map(|page| TableCellPage {
            index: page.index,
            cells: page.cells.into_iter().map(|cell| ProjectedTableCell {
                owner: owner(cell.owner.anchor, cell.owner.ancestors, cell.owner.control),
                model_cell: cell.model_cell, rows: cell.rows, columns: cell.columns,
                bounds: page_rect(cell.bounds), page_fragment: cell.page_fragment,
                text: cell.text.into_iter().map(|run| ProjectedCellText {
                    paragraph: run.paragraph, characters: run.characters, byte_start: run.byte_start,
                    bounds: page_rect(run.bounds),
                }).collect(),
                repeated_title: cell.repeated_title.map(page_rect),
            }).collect(),
            right_text_boxes: page.right_text_boxes.into_iter().map(|text_box| RightTextBox {
                owner: BodyObjectAddress {
                    anchor: app_paragraph(text_box.owner.anchor), control: text_box.owner.control,
                },
                bounds: page_rect(text_box.bounds),
            }).collect(),
            right_captions: page.right_captions.into_iter().map(|caption| RightCaption {
                owner: owner(caption.anchor, caption.ancestors, caption.control),
                bounds: page_rect(caption.bounds),
            }).collect(),
        }).collect())
    }

    fn pdf(&self, document: &Document, pages: Range<u32>) -> Result<Vec<u8>, DocumentError> {
        document.export_pdf(PageRange(pages)).map_err(pdf_export_error)
    }

    fn print_pdf(&self, document: &Document, pages: Range<u32>, omit: u8) -> Result<Vec<u8>, DocumentError> {
        document.export_print_pdf(PageRange(pages), omit).map_err(pdf_export_error)
    }

    fn printed_page_numbers(&self, document: &Document) -> Result<Vec<u32>, DocumentError> {
        document.printed_page_numbers().ok_or(DocumentError::EngineFailure)
    }

    fn preview_pdf_pages(&self, document: &Document, pages: &[u32]) -> Result<Vec<u8>, DocumentError> {
        document.preview_pdf_pages(pages).map_err(pdf_export_error)
    }

    fn pdf_pages_job(&self, document: &Document, pages: Vec<u32>) -> Result<crate::PagesJob, DocumentError> {
        let job = document.pdf_pages_job(pages);
        Ok(Box::new(move || job().map_err(pdf_export_error)))
    }

    fn encode_job(&self, document: &Document, format: DocumentFormat) -> Option<crate::PagesJob> {
        let job = document.encode_job(match format {
            DocumentFormat::Hwp => rhwp_wrap::DocumentFormat::Hwp,
            DocumentFormat::Hwpx => rhwp_wrap::DocumentFormat::Hwpx,
        })?;
        Some(Box::new(move || job().map_err(encode_error)))
    }

    fn conversion_job(&self, document: &Document) -> Option<crate::ConversionJob> {
        Some(Box::new(document.conversion_job()))
    }

    fn caret_rect(&self, document: &Document, at: TextPosition) -> Result<BodyCaretRect, DocumentError> {
        let at = rhwp_wrap::TextPosition { paragraph: body_paragraph(at.paragraph), byte: at.byte };
        let rect = document.caret_rect(at).map_err(|error| match error {
            rhwp_wrap::CaretRectError::ParagraphNotFound | rhwp_wrap::CaretRectError::InvalidPosition => DocumentError::InvalidRange,
            rhwp_wrap::CaretRectError::UnsupportedContent => DocumentError::Unsupported,
            rhwp_wrap::CaretRectError::GeometryUnavailable => DocumentError::EngineFailure,
        })?;
        Ok(app_caret(rect))
    }

    fn hit_test_body(
        &self,
        document: &Document,
        page_index: u32,
        x: f64,
        y: f64,
    ) -> Result<Option<TextPosition>, DocumentError> {
        let hit = document.hit_test_body(page_index, x, y).map_err(|error| match error {
            rhwp_wrap::BodyHitTestError::PageOutOfRange => DocumentError::InvalidPageRange,
            rhwp_wrap::BodyHitTestError::InvalidPoint => DocumentError::InvalidPoint,
            rhwp_wrap::BodyHitTestError::GeometryUnavailable => DocumentError::EngineFailure,
        })?;
        Ok(hit.map(app_position))
    }

    fn set_body_character_format(
        &self,
        document: &mut Document,
        range: TextRange,
        format: CharacterFormat,
    ) -> Result<bool, DocumentError> {
        let range = rhwp_wrap::TextRange {
            paragraph: body_paragraph(range.paragraph),
            bytes: range.bytes,
        };
        let format = rhwp_wrap::CharacterFormat {
            weight: format.weight.map(|value| match value {
                FontWeight::Regular => rhwp_wrap::FontWeight::Regular,
                FontWeight::Bold => rhwp_wrap::FontWeight::Bold,
            }),
            slant: format.slant.map(|value| match value {
                FontSlant::Upright => rhwp_wrap::FontSlant::Upright,
                FontSlant::Italic => rhwp_wrap::FontSlant::Italic,
            }),
        };
        document.set_body_character_format(range, format).map(|result| result.changed).map_err(edit_error)
    }

    fn body_range_has_single_character_shape(&self, document: &Document, range: TextRange) -> Result<bool, DocumentError> {
        document.body_range_has_single_character_shape(rhwp_wrap::TextRange {
            paragraph: body_paragraph(range.paragraph), bytes: range.bytes,
        }).map_err(edit_error)
    }

    fn body_character_format_at(&self, document: &Document, at: TextPosition) -> Result<BodyCharacterFormat, DocumentError> {
        let format = document.body_character_format_at(engine_position(at)).map_err(character_query_error)?;
        Ok(BodyCharacterFormat { weight: app_weight(format.weight), slant: app_slant(format.slant) })
    }

    fn body_underline_at(&self, document: &Document, at: TextPosition) -> Result<BodyUnderline, DocumentError> {
        document.body_underline_at(engine_position(at)).map(app_underline).map_err(character_query_error)
    }

    fn set_body_underline(&self, document: &mut Document, range: TextRange, enabled: bool) -> Result<bool, DocumentError> {
        let range = rhwp_wrap::TextRange { paragraph: body_paragraph(range.paragraph), bytes: range.bytes };
        document.set_body_underline(range, enabled).map(|result| result.changed).map_err(edit_error)
    }

    fn body_strike_at(&self, document: &Document, at: TextPosition) -> Result<Option<bool>, DocumentError> {
        document.body_strike_at(engine_position(at)).map_err(character_query_error)
    }

    fn set_body_strike(&self, document: &mut Document, range: TextRange, enabled: bool) -> Result<bool, DocumentError> {
        let range = rhwp_wrap::TextRange { paragraph: body_paragraph(range.paragraph), bytes: range.bytes };
        document.set_body_strike(range, enabled).map(|result| result.changed).map_err(edit_error)
    }

    fn body_text_color_at(&self, document: &Document, at: TextPosition) -> Result<[u8; 4], DocumentError> {
        document.body_text_color_at(engine_position(at)).map_err(character_query_error)
    }

    fn set_body_text_color(&self, document: &mut Document, range: TextRange, rgb: [u8; 3]) -> Result<bool, DocumentError> {
        let range = rhwp_wrap::TextRange { paragraph: body_paragraph(range.paragraph), bytes: range.bytes };
        document.set_body_text_color(range, rgb).map(|result| result.changed).map_err(edit_error)
    }

    fn body_shade_color_at(&self, document: &Document, at: TextPosition) -> Result<[u8; 4], DocumentError> {
        document.body_shade_color_at(engine_position(at)).map_err(character_query_error)
    }

    fn set_body_shade_color(&self, document: &mut Document, range: TextRange, rgb: [u8; 3]) -> Result<bool, DocumentError> {
        let range = rhwp_wrap::TextRange { paragraph: body_paragraph(range.paragraph), bytes: range.bytes };
        document.set_body_shade_color(range, rgb).map(|result| result.changed).map_err(edit_error)
    }

    fn body_script_at(&self, document: &Document, at: TextPosition) -> Result<crate::BodyScript, DocumentError> {
        document.body_script_at(engine_position(at)).map(|script| match script {
            rhwp_wrap::BodyScript::Normal => crate::BodyScript::Normal,
            rhwp_wrap::BodyScript::Superscript => crate::BodyScript::Superscript,
            rhwp_wrap::BodyScript::Subscript => crate::BodyScript::Subscript,
        }).map_err(character_query_error)
    }

    fn set_body_script(&self, document: &mut Document, range: TextRange, script: crate::BodyScript) -> Result<bool, DocumentError> {
        let range = rhwp_wrap::TextRange { paragraph: body_paragraph(range.paragraph), bytes: range.bytes };
        let script = match script {
            crate::BodyScript::Normal => rhwp_wrap::BodyScript::Normal,
            crate::BodyScript::Superscript => rhwp_wrap::BodyScript::Superscript,
            crate::BodyScript::Subscript => rhwp_wrap::BodyScript::Subscript,
        };
        document.set_body_script(range, script).map(|result| result.changed).map_err(edit_error)
    }

    fn set_plain_body_character_shape(&self, document: &mut Document, range: TextRange) -> Result<bool, DocumentError> {
        let range = rhwp_wrap::TextRange { paragraph: body_paragraph(range.paragraph), bytes: range.bytes };
        document.set_plain_body_character_shape(range).map(|result| result.changed).map_err(edit_error)
    }

    fn body_font_size_at(&self, document: &Document, at: TextPosition) -> Result<i32, DocumentError> {
        document.body_font_size_at(engine_position(at)).map_err(character_query_error)
    }

    fn set_body_font_size(&self, document: &mut Document, range: TextRange, size: i32) -> Result<bool, DocumentError> {
        let range = rhwp_wrap::TextRange { paragraph: body_paragraph(range.paragraph), bytes: range.bytes };
        document.set_body_font_size(range, size).map(|result| result.changed).map_err(edit_error)
    }

    fn body_font_ids_at(&self, document: &Document, at: TextPosition) -> Result<[u16; 7], DocumentError> {
        document.body_font_ids_at(engine_position(at)).map_err(character_query_error)
    }

    fn body_font_range_ids(&self, document: &Document, range: TextRange) -> Result<([u16; 7], [bool; 7]), DocumentError> {
        let range = rhwp_wrap::TextRange { paragraph: body_paragraph(range.paragraph), bytes: range.bytes };
        document.body_font_range_ids(range).map_err(edit_error)
    }

    fn is_plain_ttf_font(&self, document: &Document, language: usize, id: u16) -> Result<bool, DocumentError> {
        document.is_plain_ttf_font(language, id).map_err(edit_error)
    }

    fn font_declarations(&self, document: &Document, language: usize) -> Result<Vec<(u16, String)>, DocumentError> {
        document.font_declarations(language).map_err(edit_error)
    }

    fn add_verified_ttf_to_body_fonts(
        &self, document: &mut Document, range: TextRange, names: [&str; 7], confirmed_ttf: [bool; 7],
    ) -> Result<bool, DocumentError> {
        let range = rhwp_wrap::TextRange { paragraph: body_paragraph(range.paragraph), bytes: range.bytes };
        document.add_verified_ttf_to_body_fonts(range, names, confirmed_ttf).map(|result| result.changed).map_err(edit_error)
    }

    fn set_body_font_ids(&self, document: &mut Document, range: TextRange, font_ids: [u16; 7]) -> Result<bool, DocumentError> {
        let range = rhwp_wrap::TextRange { paragraph: body_paragraph(range.paragraph), bytes: range.bytes };
        document.set_body_font_ids(range, font_ids).map(|result| result.changed).map_err(edit_error)
    }

    fn body_character_metrics_at(&self, document: &Document, at: TextPosition) -> Result<crate::BodyCharacterMetrics, DocumentError> {
        document.body_character_metrics_at(engine_position(at)).map_err(character_query_error).map(|metrics| crate::BodyCharacterMetrics {
            ratios: metrics.ratios, spacings: metrics.spacings, relative_sizes: metrics.relative_sizes, offsets: metrics.offsets,
        })
    }

    fn set_body_character_metrics(&self, document: &mut Document, range: TextRange, metrics: crate::BodyCharacterMetrics) -> Result<bool, DocumentError> {
        let range = rhwp_wrap::TextRange { paragraph: body_paragraph(range.paragraph), bytes: range.bytes };
        let metrics = rhwp_wrap::BodyCharacterMetrics {
            ratios: metrics.ratios, spacings: metrics.spacings, relative_sizes: metrics.relative_sizes, offsets: metrics.offsets,
        };
        document.set_body_character_metrics(range, metrics).map(|result| result.changed).map_err(edit_error)
    }

    fn body_character_effects_at(&self, document: &Document, at: TextPosition) -> Result<crate::BodyCharacterEffects, DocumentError> {
        document.body_character_effects_at(engine_position(at)).map_err(character_query_error).map(|effects| crate::BodyCharacterEffects {
            outline: effects.outline, shadow: effects.shadow, shadow_x: effects.shadow_x, shadow_y: effects.shadow_y,
            shadow_color: effects.shadow_color, underline_top: effects.underline_top, underline_shape: effects.underline_shape,
            underline_color: effects.underline_color, strike_shape: effects.strike_shape,
            strike_color: effects.strike_color, emphasis: effects.emphasis, kerning: effects.kerning, emboss: effects.emboss, engrave: effects.engrave,
        })
    }

    fn set_body_character_effects(&self, document: &mut Document, range: TextRange, effects: crate::BodyCharacterEffects) -> Result<bool, DocumentError> {
        let range = rhwp_wrap::TextRange { paragraph: body_paragraph(range.paragraph), bytes: range.bytes };
        let effects = rhwp_wrap::BodyCharacterEffects {
            outline: effects.outline, shadow: effects.shadow, shadow_x: effects.shadow_x, shadow_y: effects.shadow_y,
            shadow_color: effects.shadow_color, underline_top: effects.underline_top, underline_shape: effects.underline_shape,
            underline_color: effects.underline_color, strike_shape: effects.strike_shape,
            strike_color: effects.strike_color, emphasis: effects.emphasis, kerning: effects.kerning, emboss: effects.emboss, engrave: effects.engrave,
        };
        document.set_body_character_effects(range, effects).map(|result| result.changed).map_err(edit_error)
    }

    fn body_character_decoration_at(&self, document: &Document, at: TextPosition) -> Result<(Option<[u8; 3]>, Option<[u8; 3]>), DocumentError> {
        document.body_character_decoration_at(engine_position(at)).map_err(character_query_error)
    }

    fn set_body_character_decoration(
        &self, document: &mut Document, range: TextRange, border: Option<[u8; 3]>, fill: Option<[u8; 3]>,
    ) -> Result<bool, DocumentError> {
        let range = rhwp_wrap::TextRange { paragraph: body_paragraph(range.paragraph), bytes: range.bytes };
        document.set_body_character_decoration(range, border, fill).map(|result| result.changed).map_err(edit_error)
    }

    fn body_character_frame_at(&self, document: &Document, at: TextPosition) -> Result<crate::CharacterFrame, DocumentError> {
        let frame = document.body_character_frame_at(engine_position(at)).map_err(character_query_error)?;
        Ok(crate::CharacterFrame { sides: frame.sides, fill: frame.fill, pattern: frame.pattern })
    }

    fn set_body_character_frame(&self, document: &mut Document, range: TextRange, frame: crate::CharacterFrame) -> Result<bool, DocumentError> {
        let range = rhwp_wrap::TextRange { paragraph: body_paragraph(range.paragraph), bytes: range.bytes };
        let frame = rhwp_wrap::CharacterFrame { sides: frame.sides, fill: frame.fill, pattern: frame.pattern };
        document.set_body_character_frame(range, frame).map(|result| result.changed).map_err(edit_error)
    }

    fn editable_body_paragraphs<'a>(&self, document: &'a Document) -> impl Iterator<Item = (Paragraph, &'a str)> + 'a {
        document.editable_body_paragraphs().map(|entry| (
            Paragraph { section: entry.paragraph.section, index: entry.paragraph.paragraph },
            entry.text,
        ))
    }

    fn searchable_body_paragraphs<'a>(&self, document: &'a Document) -> impl Iterator<Item = (Paragraph, &'a str)> + 'a {
        document.searchable_body_paragraphs().map(|entry| (
            Paragraph { section: entry.paragraph.section, index: entry.paragraph.paragraph },
            entry.text,
        ))
    }

    fn editable_body_addresses_in_section<'a>(
        &self, document: &'a Document, section: usize,
    ) -> impl Iterator<Item = Paragraph> + 'a {
        document.editable_body_paragraphs_in_section(section).map(|entry| Paragraph {
            section: entry.paragraph.section,
            index: entry.paragraph.paragraph,
        })
    }

    fn replace_body_ranges(
        &self,
        document: &mut Document,
        ranges: &[TextRange],
        replacement: &str,
    ) -> Result<usize, DocumentError> {
        let original_ranges: Vec<_> = ranges.iter().map(|range| rhwp_wrap::TextRange {
            paragraph: body_paragraph(range.paragraph),
            bytes: range.bytes.clone(),
        }).collect();
        document.replace_body_text_ranges(&original_ranges, replacement).map_err(edit_error)
    }
}

fn pdf_export_error(error: rhwp_wrap::PdfExportError) -> DocumentError {
    match error {
        rhwp_wrap::PdfExportError::InvalidPageRange => DocumentError::InvalidPageRange,
        rhwp_wrap::PdfExportError::RenderFailed => DocumentError::EngineFailure,
    }
}

fn app_run(run: rhwp_wrap::PageTextRun) -> PageTextRun {
    PageTextRun {
        text: run.text,
        bounds: page_rect(run.bounds),
        baseline_y: run.baseline_y,
        font_family: run.font_family,
        font_size: run.font_size,
        font_weight: app_weight(run.font_weight),
        font_slant: app_slant(run.font_slant),
        underline: app_underline(run.underline),
        color: run.color, highlight: run.highlight, letter_spacing: run.letter_spacing, width_ratio: run.width_ratio,
        effects: run_effects(run.effects),
    }
}

fn run_effects(effects: rhwp_wrap::RunEffects) -> crate::RunEffects {
    crate::RunEffects {
        script: effects.script, under: effects.under, shift: effects.shift, outline: effects.outline,
        lines_underline: effects.lines_underline,
        lines: effects.lines.into_iter().map(|line| crate::RunStroke {
            from: line.from, to: line.to, y: line.y, width: line.width, shape: line.shape, color: line.color,
        }).collect(),
        marks: effects.marks.into_iter().map(|mark| crate::RunMark { ch: mark.ch, x: mark.x, y: mark.y, size: mark.size }).collect(), vertical: effects.vertical, justified: effects.justified,
    }
}

fn project_layout(layout: rhwp_wrap::PageLayout) -> PageLayout {
        let pages = layout.pages.into_iter().map(|page| DocumentPage {
            drawings: page_drawings::app_drawings(&page),
            gradient_background: page.gradient_background.map(|gradient| crate::PageGradientPaint {
                bounds: page_rect(gradient.bounds), start: gradient.start, end: gradient.end, stops: gradient.stops,
            }),
            png_background: page.png_background.map(|image| crate::PagePngBackground {
                bounds: page_rect(image.bounds), clip: page_rect(image.clip), png: image.png,
                repeats: image.repeats.into_iter().map(page_rect).collect(),
            }),
            index: page.index, solid_background: page.solid_background.map(|(bounds, color)| (page_rect(bounds), color)),
            cell_backgrounds: page.cell_backgrounds.into_iter().map(|(bounds, color)| (page_rect(bounds), color)).collect(),
            paragraph_backgrounds: page.paragraph_backgrounds.into_iter().map(|(bounds, color)| (page_rect(bounds), color)).collect(),
            paragraph_borders: page.paragraph_borders.into_iter().map(|(bounds, color, width)| (page_rect(bounds), color, width)).collect(),
            size: page_rect(page.size),
            text: page.text.into_iter().map(app_run).collect(),
            note_marks: page.note_marks.into_iter().map(app_run).collect(),
            tables: page.tables.into_iter().map(page_rect).collect(),
            table_cells: page.table_cells.into_iter().map(app_cell_region).collect(),
            merged_cells: page.merged_cells.into_iter().map(app_cell_region).collect(),
            basic_rectangle: page.basic_rectangle.map(|item| crate::model::PageBasicRectangle {
                owner: BodyObjectAddress {
                    anchor: Paragraph { section: item.owner.anchor.section, index: item.owner.anchor.paragraph },
                    control: item.owner.control,
                },
                bounds: page_rect(item.bounds),
                fill: item.fill,
                stroke: item.stroke,
            }),
            basic_rectangle_pair: page.basic_rectangle_pair.map(|items| items.map(|item| crate::model::PageBasicRectangle {
                owner: BodyObjectAddress {
                    anchor: Paragraph { section: item.owner.anchor.section, index: item.owner.anchor.paragraph },
                    control: item.owner.control,
                },
                bounds: page_rect(item.bounds),
                fill: item.fill,
                stroke: item.stroke,
            })),
            basic_rectangle_triple: page.basic_rectangle_triple.map(|items| items.map(|item| crate::model::PageBasicRectangle {
                owner: BodyObjectAddress {
                    anchor: Paragraph { section: item.owner.anchor.section, index: item.owner.anchor.paragraph },
                    control: item.owner.control,
                },
                bounds: page_rect(item.bounds),
                fill: item.fill,
                stroke: item.stroke,
            })),
            basic_rectangle_set: page.basic_rectangle_set.into_iter().map(|item| crate::model::PageBasicRectangle {
                owner: BodyObjectAddress {
                    anchor: Paragraph { section: item.owner.anchor.section, index: item.owner.anchor.paragraph },
                    control: item.owner.control,
                },
                bounds: page_rect(item.bounds),
                fill: item.fill,
                stroke: item.stroke,
            }).collect(),
            rotated_text_boxes: page.rotated_text_boxes.into_iter().map(|item| crate::model::PageRotatedTextBox {
                owner: BodyObjectAddress {
                    anchor: Paragraph { section: item.owner.anchor.section, index: item.owner.anchor.paragraph },
                    control: item.owner.control,
                },
                frame: page_rect(item.frame),
                rotation: item.rotation,
                bounds: page_rect(item.bounds),
                story_paragraphs: item.story_paragraphs,
                story_runs: item.story_runs.map(|runs| crate::TextBoxStoryRuns {
                    first: runs.first, count: runs.count, utf16_len: runs.utf16_len,
                }),
            }).collect(),
            simple_shapes: page.simple_shapes.into_iter().map(|shape| match shape {
                rhwp_wrap::PageSimpleShape::Ellipse { bounds, fill, stroke } =>
                    crate::model::PageSimpleShape::Ellipse { bounds: page_rect(bounds), fill, stroke },
                rhwp_wrap::PageSimpleShape::Line { from, to, color, width } =>
                    crate::model::PageSimpleShape::Line { from, to, color, width },
                rhwp_wrap::PageSimpleShape::Path { points, closed, fill, stroke } =>
                    crate::model::PageSimpleShape::Path { points, closed, fill, stroke },
                rhwp_wrap::PageSimpleShape::Mark { points, fill, stroke } =>
                    crate::model::PageSimpleShape::Mark { points, fill, stroke },
            }).collect(),
            simple_shape_owners: page.simple_shape_owners.into_iter()
                .map(|owner| owner.map(|owner| crate::BodyObjectAddress { anchor: app_paragraph(owner.anchor), control: owner.control })).collect(),
            paragraph_patterns: page.paragraph_patterns.into_iter()
                .map(|(bounds, kind, ink)| (page_rect(bounds), kind, ink)).collect(),
            rules: page.rules.into_iter().map(|rule| crate::model::PageRule {
                from: rule.from, to: rule.to, color: rule.color, width: rule.width, dash: rule.dash,
            }).collect(),
            cell_text_boxes: page.cell_text_boxes.into_iter().map(|item| crate::model::PageCellTextBox {
                owner: crate::CellTextBoxAddress {
                    table: BodyObjectAddress {
                        anchor: Paragraph { section: item.owner.table.anchor.section, index: item.owner.table.anchor.paragraph },
                        control: item.owner.table.control,
                    },
                    cell: item.owner.cell, paragraph: item.owner.paragraph, control: item.owner.control,
                },
                bounds: page_rect(item.bounds),
                story_paragraphs: item.story_paragraphs,
            }).collect(),
            text_boxes: page.text_boxes.into_iter().map(|item| crate::model::PageTextBox {
                owner: BodyObjectAddress {
                    anchor: Paragraph { section: item.owner.anchor.section, index: item.owner.anchor.paragraph },
                    control: item.owner.control,
                },
                bounds: page_rect(item.bounds),
                restorable_selection: item.restorable_selection,
                restorable_second_paragraph: item.restorable_second_paragraph,
                restorable_middle_paragraph: item.restorable_middle_paragraph,
                restorable_plain_paragraph_count: item.restorable_plain_paragraph_count,
                stroke: item.stroke,
                captioned_story_paragraphs: item.captioned_story_paragraphs,
                story_runs: item.story_runs.map(|runs| crate::TextBoxStoryRuns {
                    first: runs.first,
                    count: runs.count,
                    utf16_len: runs.utf16_len,
                }),
                empty_caret: item.empty_caret.map(page_rect),
            }).collect(),
            equations: page.equations.into_iter().map(|equation| crate::model::PageEquation {
                owner: BodyObjectAddress {
                    anchor: Paragraph { section: equation.owner.anchor.section, index: equation.owner.anchor.paragraph },
                    control: equation.owner.control,
                },
                bounds: page_rect(equation.bounds),
                script: equation.script,
                svg_content: equation.svg_content,
            }).collect(),
            ole_objects: page.ole_previews.iter().map(|ole| crate::model::PageOleObject {
                owner: BodyObjectAddress { anchor: app_paragraph(ole.owner.anchor), control: ole.owner.control },
                bounds: page_rect(ole.bounds),
            }).collect(),
            pictures: page.pictures.into_iter().map(|picture| PagePicture {
                inline: picture.inline,
                owner: Some(BodyObjectAddress {
                    anchor: Paragraph { section: picture.address.anchor.section, index: picture.address.anchor.paragraph },
                    control: picture.address.control,
                }),
                bounds: page_rect(picture.bounds),
                // A WMF or EMF picture comes as it is stored; Windows draws it.
                png: crate::metafile_png::page_picture_png(picture.png, picture.bounds.width, picture.bounds.height),
            }).chain(page.bullet_pictures.into_iter().map(|picture| {
                // A 그림 글머리표 is a paragraph head, not an object: painted, never selected.
                PagePicture { owner: None, inline: true, bounds: page_rect(picture.bounds), png: picture.png }
            })).chain(page.ole_previews.into_iter().filter_map(|ole| {
                // An OLE object is drawn by its own picture, twice as fine as the page so it stays sharp.
                let (width, height) = ((ole.bounds.width * 2.0).round() as u32, (ole.bounds.height * 2.0).round() as u32);
                crate::metafile_png::metafile_png(&ole.metafile, ole.wmf, width, height)
                    .map(|png| PagePicture { owner: None, inline: false, bounds: page_rect(ole.bounds), png })
            })).collect(),
        }).collect();
        PageLayout { total_pages: layout.total_pages, pages }
}

impl RhwpWrap {
    pub(crate) fn two_paragraph_footnote_view(
        document: &Document, page: u32, address: BodyNoteAddress,
    ) -> Result<Option<String>, DocumentError> {
        document.two_paragraph_footnote_view(page, engine_note(address)).map_err(note_error)
    }

    pub(crate) fn three_paragraph_footnote_view(
        document: &Document, page: u32, address: BodyNoteAddress,
    ) -> Result<String, DocumentError> {
        document.three_paragraph_footnote_view(page, engine_note(address)).map_err(note_error)
    }

    pub(crate) fn extended_root_footnote_view(document: &Document, page: u32, address: BodyNoteAddress) -> Result<String, DocumentError> {
        document.extended_root_footnote_view(page, engine_note(address)).map_err(note_error)
    }

    pub(crate) fn page_cell_footnote_views(
        document: &Document, page: u32,
    ) -> Result<Vec<crate::note_editing::CellFootnoteView>, DocumentError> {
        let views = document.page_cell_footnote_views(page).map_err(note_error)?;
        Ok(views.into_iter().map(|view| crate::note_editing::CellFootnoteView {
            cell: app_cell(view.cell), control: view.control, number: view.number,
            text: view.text, style_fingerprints: view.style_fingerprints,
        }).collect())
    }

    pub(crate) fn page_nested_cell_footnotes(
        document: &Document, page: u32,
    ) -> Result<Vec<(crate::NestedCellAddress, usize)>, DocumentError> {
        let views = document.page_nested_cell_footnote_views(page).map_err(note_error)?;
        Ok(views.into_iter().map(|view| {
            let path = view.address.path.into_iter().map(|step| crate::CellPathStep {
                control: step.control, row: step.row, column: step.column, paragraph: step.paragraph,
            }).collect();
            (crate::NestedCellAddress { anchor: app_paragraph(view.address.anchor), path }, view.byte)
        }).collect())
    }

    pub(crate) fn page_text_box_footnote_views(
        document: &Document, page: u32,
    ) -> Result<Vec<crate::note_editing::TextBoxFootnoteView>, DocumentError> {
        let views = document.page_text_box_footnote_views(page).map_err(note_error)?;
        Ok(views.into_iter().map(|view| crate::note_editing::TextBoxFootnoteView {
            owner: crate::BodyObjectAddress { anchor: app_paragraph(view.owner.anchor), control: view.owner.control },
            paragraph: view.paragraph, control: view.control, number: view.number,
            text: view.text, style_fingerprints: view.style_fingerprints,
        }).collect())
    }

    pub(crate) fn four_paragraph_footnote_view(
        document: &Document, page: u32, address: BodyNoteAddress,
    ) -> Result<String, DocumentError> {
        document.four_paragraph_footnote_view(page, engine_note(address)).map_err(note_error)
    }

    pub(crate) fn two_paragraph_header_footer(
        document: &Document, page: u32, address: HeaderFooterAddress,
    ) -> Option<(String, [[u8; 32]; 2])> {
        let view = document.two_paragraph_header_footer(page, engine_footer(address))?;
        Some((view.text, view.style_fingerprint))
    }

    pub(crate) fn header_footer_form(
        document: &Document, page: u32, address: HeaderFooterAddress,
    ) -> Option<(String, Vec<[u8; 32]>)> {
        let form = document.header_footer_form(page, engine_footer(address))?;
        Some((form.text, form.style_fingerprints))
    }

    pub(crate) fn header_footer_view(
        document: &Document, page: u32, address: HeaderFooterAddress,
    ) -> Option<(String, Vec<[u8; 32]>)> {
        let view = document.header_footer_view(page, engine_footer(address))?;
        Some((view.text, view.style_fingerprints))
    }

    #[cfg(windows)]
    pub(crate) fn root_footnote_story_evidence(
        document: &Document, address: BodyNoteAddress,
    ) -> Option<crate::story_evidence::StoryEvidence> {
        let formats = document.root_footnote_format_evidence(engine_note(address))?;
        engine_calls::story_evidence(crate::story_evidence::StoryOwner::RootFootnote(address), formats)
    }

    #[cfg(windows)]
    pub(crate) fn header_footer_story_evidence(
        document: &Document, address: HeaderFooterAddress,
    ) -> Option<crate::story_evidence::StoryEvidence> {
        let formats = document.header_footer_format_evidence(engine_footer(address))?;
        engine_calls::story_evidence(crate::story_evidence::StoryOwner::HeaderFooter(address), formats)
    }

    pub(crate) fn direct_story_form(document: &Document) -> Result<form_projection::StoryFormProjection, DocumentError> {
        document.direct_story_form().map(form_projection::StoryFormProjection).map_err(edit_error)
    }

    pub(crate) fn page_after_caret(
        document: &Document, at: TextPosition, displayed: u32,
    ) -> Result<(Option<BodyCaretRect>, PageLayout), DocumentError> {
        let position = rhwp_wrap::TextPosition { paragraph: body_paragraph(at.paragraph), byte: at.byte };
        let (caret, layout) = document.page_after_caret(position, displayed).map_err(layout_error)?;
        Ok((caret.map(app_caret), project_layout(layout)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rectangle_size_distinguishes_invalid_page_from_unsupported_content() {
        let engine = RhwpWrap;
        let document = engine.create().unwrap();
        let owner = BodyObjectAddress { anchor: Paragraph { section: 0, index: 0 }, control: 0 };

        assert_eq!(engine.rectangle_size(&document, u32::MAX, owner), Err(DocumentError::InvalidPageRange));
        assert_eq!(engine.rectangle_size(&document, 1, owner), Err(DocumentError::InvalidPageRange));
        assert_eq!(engine.rectangle_size(&document, 0, owner), Err(DocumentError::Unsupported));
    }

    /// 글자에 따라 줄 간격 (12-16): a 10.5pt paragraph at 160% steps 1050 + 628 HWPUNIT a line,
    /// as Hangul 2024 stores it (4 × round(⌊1050/4⌋ × 0.6)), not 1050 + 632 (0.053 DIP a line, so
    /// ten lines tell them apart through the caret's 0.1 DIP rounding).
    #[test]
    fn percent_line_spacing_steps_lines_like_hangul() {
        let mut editor = crate::open();
        let blank = editor.create_document().unwrap();
        let first = Paragraph { section: 0, index: 0 };
        let text = "가나다라마바사아자차카타파하 ABCDEFG abcdefg 0123456789 ".repeat(14);
        let typed = editor.replace_text(crate::ReplaceText {
            version: blank, range: crate::TextRange { paragraph: first, bytes: 0..0 }, replacement: &text,
        }).unwrap();
        let sized = editor.set_body_font_size(typed, crate::TextRange { paragraph: first, bytes: 0..text.len() }, 1050).unwrap();
        let spaced = editor.set_body_percent_line_spacing(sized, first, 160).unwrap();
        let top = editor.caret_rect(spaced, TextPosition { paragraph: first, byte: 0 }).unwrap();
        let end = editor.caret_rect(spaced, TextPosition { paragraph: first, byte: text.len() }).unwrap();
        let step = f64::from(1050 + 628) / 75.0;
        let lines = ((end.y - top.y) / step).round();
        assert!(lines >= 8.0, "{} {}", top.y, end.y);
        assert!((end.y - top.y - lines * step).abs() < 0.15, "{} lines: {} {}", lines, top.y, end.y);
    }

    /// 표 만들기 (Ctrl+N,T) makes a body table as Hangul 2024 does: it splits at a page edge
    /// (HWPX "CELL", the engine's row break) with 제목 줄 자동 반복 and no title row, saved too.
    #[test]
    fn new_body_table_splits_at_page_edge_with_title_repeat_like_hangul() {
        let mut editor = crate::open();
        let blank = editor.create_document().unwrap();
        let at = TextPosition { paragraph: Paragraph { section: 0, index: 0 }, byte: 0 };
        let created = editor.insert_table_with_layout(
            blank, at, 3, 3, PageLength(41_952), None, crate::TablePlacement::default(),
        ).unwrap();
        let expected = crate::TablePagination { page_break: crate::TablePageBreak::Row, header_rows: 0, repeat_header: true };
        assert_eq!(editor.table_pagination(created.version, created.table), Ok(expected));
        for format in [crate::DocumentFormat::Hwp, crate::DocumentFormat::Hwpx] {
            let bytes = editor.encode_document(created.version, format).unwrap();
            let reopened = editor.open_document(&bytes).unwrap();
            assert_eq!(editor.table_pagination(reopened, created.table), Ok(expected), "{format:?}");
        }
    }

    /// 주석 모양 then a new 각주: the new note takes the section's 번호 모양 and decorations and
    /// the next number from the shape's 시작 번호, drawn in the footnote area (`(다]`, `(라]`)
    /// and kept in both formats, as Hangul 2024 does (12-14).
    #[test]
    fn a_footnote_added_after_a_note_shape_takes_its_look_and_number() {
        use crate::note_editing::BodyNoteKind;
        let mut editor = crate::open();
        let blank = editor.create_document().unwrap();
        let first = Paragraph { section: 0, index: 0 };
        let typed = editor.replace_text(crate::ReplaceText {
            version: blank, range: crate::TextRange { paragraph: first, bytes: 0..0 }, replacement: "one two",
        }).unwrap();
        let noted = editor.add_body_note(typed, TextPosition { paragraph: first, byte: 3 }, BodyNoteKind::Footnote).unwrap().version;
        let mut shape = editor.note_shape(noted, 0, false).unwrap().unwrap();
        (shape.number_format, shape.prefix, shape.suffix, shape.numbering, shape.start_number) = (8, Some('('), Some(']'), 1, 3);
        let shaped = editor.set_note_shapes(noted, &[(None, false, shape)]).unwrap();
        let added = editor.add_body_note(shaped, TextPosition { paragraph: first, byte: "one two".len() }, BodyNoteKind::Footnote).unwrap().version;
        let labels = |editor: &crate::Jueony, version| -> Vec<String> {
            editor.page_layout(version, 0..1).unwrap().pages[0].text.iter()
                .map(|run| run.text.clone()).filter(|text| text.starts_with('(')).collect()
        };
        assert_eq!(labels(&editor, added), ["(다]", "(라]"]);
        for format in [crate::DocumentFormat::Hwp, crate::DocumentFormat::Hwpx] {
            let reopened = editor.open_document(&editor.encode_document(added, format).unwrap()).unwrap();
            assert_eq!(labels(&editor, reopened), ["(다]", "(라]"], "{format:?}");
        }
    }

    /// 편집 용지의 글자 격자 and 줄 격자 set again in Jueony lay the section out as Hangul 2024
    /// does (12-18): centred and right aligned 가나다라 on 1200 stand 15 and 31 cells after the
    /// left aligned one, and a paragraph on the 2000 line grid after one off it starts on the next
    /// grid line plus whole pitches for its spacing before (Hangul's 18000, drawn 200 lower).
    #[test]
    fn grids_set_in_page_setup_place_lines_as_hangul() {
        let mut editor = crate::open();
        let file = editor.open_document(include_bytes!("../../../../engine/rhwp-wrap/tests/fixtures/hangul-char-grid-align-1200-hangul.hwpx")).unwrap();
        let plain = editor.set_section_range_page_grid(file, 0..1, (0, 0)).unwrap();
        let grid = editor.set_section_range_page_grid(plain, 0..1, (0, 1200)).unwrap();
        let x: Vec<f64> = editor.page_layout(grid, 0..1).unwrap().pages[0].text.iter()
            .filter(|run| run.text.starts_with('가')).map(|run| run.bounds.x * 75.0).collect();
        assert!(((x[0] - x[2]) / 1200.0 - 15.0).abs() < 0.05 && ((x[1] - x[2]) / 1200.0 - 31.0).abs() < 0.05, "{x:?}");
        let file = editor.open_document(include_bytes!("../../../../engine/rhwp-wrap/tests/fixtures/hangul-line-grid-spacing-2000-hangul.hwpx")).unwrap();
        let plain = editor.set_section_range_page_grid(file, 0..1, (0, 0)).unwrap();
        let grid = editor.set_section_range_page_grid(plain, 0..1, (2000, 0)).unwrap();
        let mut baselines: Vec<i64> = editor.page_layout(grid, 0..1).unwrap().pages[0].text.iter()
            .map(|run| (run.baseline_y * 75.0).round() as i64).collect();
        baselines.dedup();
        // Paragraph 4 (200 before) after paragraph 3 (off the grid at 14000, 300 after): Hangul
        // 18000, drawn 200 into its pitch; paragraph 6 (off the grid, 500 before) after paragraph 5
        // (22000, 350 after): 26500.
        assert!((baselines[4] - baselines[3] - (18000 + 200 - 14000)).abs() <= 1, "{baselines:?}");
        assert!((baselines[6] - baselines[5] - (26500 - 22000 - 200)).abs() <= 1, "{baselines:?}");
    }

    /// 주석 모양의 단 각주 위치 in three columns (Hangul 2024's file, 각 단 아래): the third
    /// column's note is drawn under the third column; set to 전단 it joins the others across the
    /// page from its left edge, and 오른쪽 단 아래 takes the first column's notes to the right.
    #[test]
    fn footnotes_follow_the_column_placement() {
        let mut editor = crate::open();
        let each = editor.open_document(include_bytes!("../../../../engine/rhwp-wrap/tests/fixtures/hangul-note-columns-each.hwpx")).unwrap();
        let note_x = |editor: &crate::Jueony, version, label: &str| -> f64 {
            editor.page_layout(version, 0..1).unwrap().pages[0].text.iter()
                .find(|run| run.text.contains(label)).map(|run| run.bounds.x).unwrap()
        };
        assert!(note_x(&editor, each, "note a") < 150.0 && note_x(&editor, each, "note c") > 500.0);
        // Hangul re-breaks the columns with the new reservation: under 전단 every column holds
        // 38 lines, so line 39 (stored at the foot of column 1) starts column 2.
        let first_column_lines = |editor: &crate::Jueony, version| -> usize {
            editor.page_layout(version, 0..1).unwrap().pages[0].text.iter()
                .filter(|run| run.text.trim_start().starts_with("Line") && run.bounds.x < 250.0).count()
        };
        let before = first_column_lines(&editor, each);
        let mut shape = editor.note_shape(each, 0, false).unwrap().unwrap();
        shape.placement = 1;
        let merged = editor.set_note_shapes(each, &[(None, false, shape.clone())]).unwrap();
        assert!(note_x(&editor, merged, "note c") < 150.0);
        assert_eq!((before, first_column_lines(&editor, merged)), (39, 38), "lines in column 1 before and after 전단");
        shape.placement = 2;
        let right = editor.set_note_shapes(merged, &[(None, false, shape)]).unwrap();
        assert!(note_x(&editor, right, "note a") > 500.0);
    }

    /// 주석 모양의 여백 in one column (Hangul 2024's file: two footnotes, 39 lines on page 1):
    /// with 구분선 위 10 mm Hangul breaks the pages again and leaves 38 lines on page 1, and so
    /// does Jueony instead of keeping the stored breaks; one undo brings the 39 lines back.
    #[test]
    fn footnote_spacings_rebreak_a_single_column_page() {
        let mut editor = crate::open();
        let two = editor.open_document(include_bytes!("../../../../engine/rhwp-wrap/tests/fixtures/hangul-note-single-two.hwpx")).unwrap();
        let lines = |editor: &crate::Jueony, version| -> usize {
            editor.page_layout(version, 0..1).unwrap().pages[0].text.iter()
                .filter(|run| run.text.trim_start().starts_with("Line")).count()
        };
        let before = lines(&editor, two);
        let mut shape = editor.note_shape(two, 0, false).unwrap().unwrap();
        shape.above = 2834;
        let spaced = editor.set_note_shapes(two, &[(None, false, shape)]).unwrap();
        assert_eq!((before, lines(&editor, spaced)), (39, 38), "lines on page 1 before and after 구분선 위 10 mm");
        let undone = editor.undo(spaced).unwrap();
        assert_eq!(lines(&editor, undone), 39);
    }

    /// A long footnote near the page bottom (Hangul 2024, 12-16: ten one-line paragraphs after
    /// line 38 of an A4 page): Hangul keeps line 38 and the note's first three lines on page 1
    /// and continues the other seven at the bottom of page 2. Jueony draws Hangul's file so,
    /// and still does after an edit makes the engine break the pages itself.
    #[test]
    fn a_long_footnote_continues_on_the_next_page_like_hangul() {
        let mut editor = crate::open();
        let file = editor.open_document(include_bytes!("../../../../engine/rhwp-wrap/tests/fixtures/hangul-note-split-38.hwpx")).unwrap();
        let notes = |editor: &crate::Jueony, version| -> Vec<(usize, usize)> {
            editor.page_layout(version, 0..2).unwrap().pages.iter().map(|page| {
                let text: String = page.text.iter().map(|run| format!("{}\n", run.text)).collect();
                let first = (1..=10).find(|k| text.contains(&format!("38-{k}\n"))).unwrap_or(0);
                let last = (1..=10).rev().find(|k| text.contains(&format!("38-{k}\n"))).unwrap_or(0);
                (first, last)
            }).collect()
        };
        let pages = notes(&editor, file);
        assert_eq!((pages[0], pages[1]), ((1, 3), (4, 10)), "Hangul's file: {pages:?}");
        let typed = editor.replace_text(crate::ReplaceText {
            version: file, range: crate::TextRange { paragraph: Paragraph { section: 0, index: 0 }, bytes: 0..0 }, replacement: "x",
        }).unwrap();
        let pages = notes(&editor, typed);
        assert_eq!((pages[0], pages[1]), ((1, 3), (4, 10)), "after an edit: {pages:?}");
    }

    /// A long footnote in three columns (Hangul 2024, 12-16: ten one-line paragraphs after
    /// line 36 or 116 of `Line 1` .. `Line 150`): under 각 단 아래 Hangul keeps six of the note's
    /// lines under column 1 and continues four under column 2; under 전단 the note on line 116
    /// keeps two lines on page 1 and continues eight on page 2. Jueony draws Hangul's files so,
    /// and still does after an edit makes the engine break the columns itself.
    #[test]
    fn a_long_footnote_continues_in_the_next_column_like_hangul() {
        // Per page and column (x < 290, < 490, else), the note lines drawn there.
        fn note_lines(editor: &crate::Jueony, version: crate::DocumentVersion, anchor: usize) -> Vec<[Vec<usize>; 3]> {
            editor.page_layout(version, 0..2).unwrap().pages.iter().map(|page| {
                let mut columns: [Vec<usize>; 3] = Default::default();
                for run in &page.text {
                    let Some(k) = run.text.trim().strip_prefix(&format!("Note {anchor}-")).and_then(|k| k.parse().ok()) else { continue };
                    let column = if run.bounds.x < 290.0 { 0 } else if run.bounds.x < 490.0 { 1 } else { 2 };
                    columns[column].push(k);
                }
                columns
            }).collect()
        }
        let cases: [(&[u8], usize, [[std::ops::RangeInclusive<usize>; 3]; 2]); 2] = [
            (include_bytes!("../../../../engine/rhwp-wrap/tests/fixtures/hangul-note-split-columns-36-each.hwpx"), 36, [[1..=6, 7..=10, 1..=0], [1..=0, 1..=0, 1..=0]]),
            (include_bytes!("../../../../engine/rhwp-wrap/tests/fixtures/hangul-note-split-columns-116-merged.hwpx"), 116, [[1..=2, 1..=0, 1..=0], [3..=10, 1..=0, 1..=0]]),
        ];
        for (bytes, anchor, expected) in cases {
            let expected: Vec<[Vec<usize>; 3]> = expected.iter().map(|page| page.clone().map(|range| range.collect())).collect();
            let mut editor = crate::open();
            let file = editor.open_document(bytes).unwrap();
            assert_eq!(note_lines(&editor, file, anchor), expected, "Hangul's file, after line {anchor}");
            let typed = editor.replace_text(crate::ReplaceText {
                version: file, range: crate::TextRange { paragraph: Paragraph { section: 0, index: 0 }, bytes: 0..0 }, replacement: "x",
            }).unwrap();
            assert_eq!(note_lines(&editor, typed, anchor), expected, "after an edit, after line {anchor}");
        }
    }

    /// A footnote longer than a column (Hangul 2024, 12-17: a hundred one-line paragraphs after
    /// line 36 of `Line 1` .. `Line 150` in three columns): under 각 단 아래 Hangul keeps six
    /// lines under column 1, fills column 2 with 55 (no body text) and puts the last 39 under
    /// column 3; under 오른쪽 단 아래 it fills the right column with 55 and continues 45 under
    /// page 2's right column. Jueony draws Hangul's files so, and still does after an edit.
    #[test]
    fn a_footnote_longer_than_a_column_continues_like_hangul() {
        fn note_lines(editor: &crate::Jueony, version: crate::DocumentVersion) -> Vec<[Vec<usize>; 3]> {
            editor.page_layout(version, 0..2).unwrap().pages.iter().map(|page| {
                let mut columns: [Vec<usize>; 3] = Default::default();
                for run in &page.text {
                    let Some(k) = run.text.trim().strip_prefix("Note 36-").and_then(|k| k.parse().ok()) else { continue };
                    let column = if run.bounds.x < 290.0 { 0 } else if run.bounds.x < 490.0 { 1 } else { 2 };
                    columns[column].push(k);
                }
                columns
            }).collect()
        }
        let cases: [(&[u8], [[std::ops::RangeInclusive<usize>; 3]; 2]); 2] = [
            (include_bytes!("../../../../engine/rhwp-wrap/tests/fixtures/hangul-note-split-columns-100-each.hwpx"), [[1..=6, 7..=61, 62..=100], [1..=0, 1..=0, 1..=0]]),
            (include_bytes!("../../../../engine/rhwp-wrap/tests/fixtures/hangul-note-split-columns-100-right.hwpx"), [[1..=0, 1..=0, 1..=55], [1..=0, 1..=0, 56..=100]]),
        ];
        for (bytes, expected) in cases {
            let expected: Vec<[Vec<usize>; 3]> = expected.iter().map(|page| page.clone().map(|range| range.collect())).collect();
            let mut editor = crate::open();
            let file = editor.open_document(bytes).unwrap();
            assert_eq!(note_lines(&editor, file), expected, "Hangul's file");
            let typed = editor.replace_text(crate::ReplaceText {
                version: file, range: crate::TextRange { paragraph: Paragraph { section: 0, index: 0 }, bytes: 0..0 }, replacement: "x",
            }).unwrap();
            assert_eq!(note_lines(&editor, typed), expected, "after an edit");
        }
    }

    /// 주석 모양의 적용 범위 새 구역으로 (Hangul 2024, 12-14): the section splits at the caret
    /// among footnotes, only the new section takes the shapes, the numbers count on, and one undo
    /// takes back the split and the shapes together, as in Hangul.
    #[test]
    fn note_shapes_into_a_new_section_split_at_the_caret_as_one_undo() {
        use crate::note_editing::BodyNoteKind;
        let mut editor = crate::open();
        let blank = editor.create_document().unwrap();
        let first = Paragraph { section: 0, index: 0 };
        let new = Paragraph { section: 1, index: 0 };
        let typed = editor.replace_text(crate::ReplaceText {
            version: blank, range: crate::TextRange { paragraph: first, bytes: 0..0 }, replacement: "alpha beta",
        }).unwrap();
        let one = editor.add_body_note(typed, TextPosition { paragraph: first, byte: "alpha".len() }, BodyNoteKind::Footnote).unwrap().version;
        let two = editor.add_body_note(one, TextPosition { paragraph: first, byte: "alpha beta".len() }, BodyNoteKind::Footnote).unwrap().version;
        let footnote = editor.note_shape(two, 0, false).unwrap().unwrap();
        let endnote = editor.note_shape(two, 0, true).unwrap().unwrap();
        let mut hangul = footnote.clone();
        hangul.number_format = 8;
        let at = TextPosition { paragraph: first, byte: "alpha be".len() };
        let split = editor.insert_section_break_with_note_shapes(two, at, &hangul, &endnote).unwrap();
        assert_eq!(split.caret, TextPosition { paragraph: new, byte: 0 });
        assert_eq!(editor.paragraph(split.version, first).unwrap(), "alpha be");
        assert_eq!(editor.paragraph(split.version, new).unwrap(), "ta");
        assert_eq!(editor.note_shape(split.version, 0, false).unwrap(), Some(footnote.clone()));
        assert_eq!(editor.note_shape(split.version, 1, false).unwrap(), Some(hangul.clone()));
        let markers = |editor: &crate::Jueony, version| -> Vec<Vec<String>> {
            editor.page_layout(version, 0..2).unwrap().pages.iter().map(|page| {
                page.text.iter().map(|run| run.text.clone()).filter(|text| text == "1)" || text == "나)").collect()
            }).collect()
        };
        let drawn = markers(&editor, split.version);
        assert!(drawn[0].contains(&"1)".to_owned()) && drawn[1].contains(&"나)".to_owned()), "{drawn:?}");
        let undone = editor.undo(split.version).unwrap();
        assert!(editor.paragraph(undone, new).is_err(), "one undo takes back the split");
        assert_eq!(editor.paragraph(undone, first).unwrap(), "alpha beta");
        assert_eq!(editor.note_shape(undone, 0, false).unwrap(), Some(footnote));
    }

    /// 문자열을 표로 and 표를 문자열로 with Hangul 2024's 분리 방법: 문자열 "XY" with 구분자 유지
    /// keeps the delimiter in the cells (Hangul: "aXYbXYc" → "aXY", "bXY", "c"), the table takes
    /// the paragraph with none after it, and 표를 문자열로 by one 빈칸 leaves the caret at the end.
    #[test]
    fn text_and_table_convert_with_hanguls_delimiters() {
        let mut editor = crate::open();
        let blank = editor.create_document().unwrap();
        let first = Paragraph { section: 0, index: 0 };
        let typed = editor.replace_text(crate::ReplaceText {
            version: blank, range: crate::TextRange { paragraph: first, bytes: 0..0 }, replacement: "aXYbXYc",
        }).unwrap();
        let start = TextPosition { paragraph: first, byte: 0 };
        let end = TextPosition { paragraph: first, byte: "aXYbXYc".len() };
        let delimiter = crate::TableDelimiter::Text("XY".to_owned());
        let converted = editor.convert_text_to_table(typed, start, end, &delimiter, true).unwrap();
        assert_eq!(converted.caret, start);
        let table = editor.tables(converted.version, first).unwrap()[0];
        for format in [crate::DocumentFormat::Hwp, crate::DocumentFormat::Hwpx] {
            let reopened = editor.open_document(&editor.encode_document(converted.version, format).unwrap()).unwrap();
            let cells: Vec<String> = (0..3).map(|column| {
                editor.cell_paragraph(reopened, crate::CellParagraph { table, row: 0, column, paragraph: 0 }).unwrap().to_owned()
            }).collect();
            assert_eq!(cells, ["aXY", "bXY", "c"], "{format:?}");
            assert!(editor.paragraph(reopened, Paragraph { section: 0, index: 1 }).is_err(), "{format:?}: no paragraph after the table");
        }
        let text = editor.convert_table_to_delimited_text(converted.version, table, crate::TableDelimiter::Spaces).unwrap();
        assert_eq!(editor.paragraph(text.version, first).unwrap(), "aXY bXY c");
        assert_eq!(text.caret, TextPosition { paragraph: first, byte: "aXY bXY c".len() });
        assert_eq!(editor.convert_text_to_table(text.version, start, TextPosition { paragraph: first, byte: 9 },
            &crate::TableDelimiter::Spaces, false).map(|_| ()), Ok(()), "one space is not 3칸 이상의 빈칸: a 1 × 1 table");
    }

    /// A block inside a paragraph becomes a table between the text around it (Hangul 2024,
    /// 12-14), and 선 그리기 문자 turns a Hangul 97 box into a table.
    #[test]
    fn a_block_inside_a_paragraph_and_a_line_drawing_box_convert() {
        let mut editor = crate::open();
        let blank = editor.create_document().unwrap();
        let first = Paragraph { section: 0, index: 0 };
        let typed = editor.replace_text(crate::ReplaceText {
            version: blank, range: crate::TextRange { paragraph: first, bytes: 0..0 }, replacement: "xy AB\tCD zw",
        }).unwrap();
        let start = TextPosition { paragraph: first, byte: 3 };
        let converted = editor.convert_text_to_table(typed, start, TextPosition { paragraph: first, byte: 8 },
            &crate::TableDelimiter::Tab, false).unwrap();
        assert_eq!(converted.caret, start);
        assert_eq!(editor.paragraph(converted.version, first).unwrap(), "xy  zw");
        let table = editor.tables(converted.version, first).unwrap()[0];
        let cell = |version, column| editor.cell_paragraph(version, crate::CellParagraph { table, row: 0, column, paragraph: 0 }).unwrap().to_owned();
        assert_eq!([cell(converted.version, 0), cell(converted.version, 1)], ["AB", "CD"]);

        let blank = editor.create_document().unwrap();
        let mut version = editor.replace_text(crate::ReplaceText {
            version: blank, range: crate::TextRange { paragraph: first, bytes: 0..0 }, replacement: "┌─┬─┐│가│나│└─┴─┘",
        }).unwrap();
        for byte in ["┌─┬─┐│가│나│".len(), "┌─┬─┐".len()] {
            version = editor.split_paragraph(version, TextPosition { paragraph: first, byte }).unwrap().version;
        }
        let last = Paragraph { section: 0, index: 2 };
        let converted = editor.convert_text_to_table(version, TextPosition { paragraph: first, byte: 0 },
            TextPosition { paragraph: last, byte: "└─┴─┘".len() }, &crate::TableDelimiter::LineDrawing, false).unwrap();
        let table = editor.tables(converted.version, first).unwrap()[0];
        let cell = |column| editor.cell_paragraph(converted.version, crate::CellParagraph { table, row: 0, column, paragraph: 0 }).unwrap().to_owned();
        assert_eq!([cell(0), cell(1)], ["가", "나"]);
        assert_eq!(editor.paragraph(converted.version, last).unwrap(), "");
    }

    /// Paragraphs typed into a new document, split at each line.
    fn typed_lines(editor: &mut crate::Jueony, lines: &[&str]) -> crate::DocumentVersion {
        let first = Paragraph { section: 0, index: 0 };
        let blank = editor.create_document().unwrap();
        let joined = lines.concat();
        let mut version = editor.replace_text(crate::ReplaceText {
            version: blank, range: crate::TextRange { paragraph: first, bytes: 0..0 }, replacement: &joined,
        }).unwrap();
        let mut byte = joined.len();
        for line in lines[1..].iter().rev() {
            byte -= line.len();
            version = editor.split_paragraph(version, TextPosition { paragraph: first, byte }).unwrap().version;
        }
        version
    }

    /// 다단 설정 나누기 like Hangul 2024 (12-16): five lines in one column, ten in two columns,
    /// then one column again. The two-column zone shares its lines 5+5 because another zone
    /// follows on the page, and each zone starts 1134 HWPUNIT under the bottom of the lowest line
    /// before it (the 10 pt line box is 1000 high, so baselines 2134 HWPUNIT = 28.45 px apart).
    #[test]
    fn column_zones_share_out_their_lines_and_start_under_the_zone_before_like_hangul() {
        let mut editor = crate::open();
        let mut lines: Vec<String> = (1..=16).map(|line| format!("Line {line}")).collect();
        lines[4] = "Line 5Line 6".to_owned();
        lines.remove(5);
        lines[13] = "Line 15Line 16".to_owned();
        lines.remove(14);
        let lines: Vec<&str> = lines.iter().map(String::as_str).collect();
        let typed = typed_lines(&mut editor, &lines);
        let at = |index, byte| TextPosition { paragraph: Paragraph { section: 0, index }, byte };
        let one = editor.insert_multi_column_break(typed, at(13, "Line 15".len()), 1, PageLength(0)).unwrap().version;
        let zones = editor.insert_multi_column_break(one, at(4, "Line 5".len()), 2, PageLength(0)).unwrap().version;
        let page = &editor.page_layout(zones, 0..1).unwrap().pages[0];
        let run = |line: u32| page.text.iter().find(|run| run.text.trim() == format!("Line {line}"))
            .unwrap_or_else(|| panic!("Line {line}: {:?}", page.text.iter().map(|run| &run.text).collect::<Vec<_>>()));
        assert!((run(6).bounds.y - run(11).bounds.y).abs() < 0.5 && run(11).bounds.x > run(6).bounds.x + 100.0, "5+5");
        assert!((run(10).bounds.y - run(15).bounds.y).abs() < 0.5, "5+5");
        let gap = 2134.0 / 75.0;
        assert!((run(6).baseline_y - run(5).baseline_y - gap).abs() < 1.0, "zone 2 under zone 1");
        assert!((run(16).baseline_y - run(10).baseline_y - gap).abs() < 1.0, "zone 3 under zone 2");
    }

    /// 문단 아래 간격 at a 다단 설정 나누기 like Hangul 2024 (12-17): the spacing below the last
    /// paragraph of a zone is dropped at the boundary, so with 1000 HWPUNIT below line 5 line 6
    /// still starts 1134 HWPUNIT under line 5's line box. Before 12-17 the spacing below was
    /// counted.
    #[test]
    fn paragraph_spacing_below_a_column_zone_is_dropped_like_hangul() {
        let mut editor = crate::open();
        let lines = ["Line 1", "Line 2", "Line 3", "Line 4", "Line 5Line 6", "Line 7", "Line 8"];
        let typed = typed_lines(&mut editor, &lines);
        let at = |index, byte| TextPosition { paragraph: Paragraph { section: 0, index }, byte };
        // Both halves of "Line 5Line 6" keep its 문단 모양 when the break splits it.
        let five = Paragraph { section: 0, index: 4 };
        let mut spacing = editor.paragraph_geometry(typed, five).unwrap();
        spacing.spacing_after = 2000;
        let spaced = editor.set_paragraph_geometry(typed, five, spacing).unwrap();
        let version = editor.insert_multi_column_break(spaced, at(4, "Line 5".len()), 2, PageLength(0)).unwrap().version;
        let page = &editor.page_layout(version, 0..1).unwrap().pages[0];
        let run = |line: u32| page.text.iter().find(|run| run.text.trim() == format!("Line {line}"))
            .unwrap_or_else(|| panic!("Line {line}: {:?}", page.text.iter().map(|run| &run.text).collect::<Vec<_>>()));
        let gap = 2134.0 / 75.0;
        assert!((run(6).baseline_y - run(5).baseline_y - gap).abs() < 1.0,
            "line 6 at {:.2} under line 5 at {:.2}, Hangul {gap:.2}", run(6).baseline_y, run(5).baseline_y);
    }

    /// Hangul 2024 (12-17, private COM instance, 300 dpi page images): lines 1-4, "Line 5Line 6" and
    /// lines 7-11 typed, 문단 모양 위 간격 1000 HWPUNIT (and 아래 1000) on the fifth paragraph, then
    /// 다단 설정 나누기 to two columns after "Line 5". Both halves keep the shape: line 5 moves down
    /// by its spacing above, line 6 starts 1134 HWPUNIT under line 5 plus its own spacing above (the
    /// spacing below line 5 is dropped at the boundary) and line 7 follows line 6's spacing below.
    #[test]
    fn spacing_above_a_split_paragraph_opens_the_new_zone_like_hangul() {
        for below in [0, 2000] {
            let mut editor = crate::open();
            let lines = ["Line 1", "Line 2", "Line 3", "Line 4", "Line 5Line 6", "Line 7", "Line 8", "Line 9", "Line 10", "Line 11"];
            let typed = typed_lines(&mut editor, &lines);
            let five = Paragraph { section: 0, index: 4 };
            let mut spacing = editor.paragraph_geometry(typed, five).unwrap();
            spacing.spacing_before = 2000;
            spacing.spacing_after = below;
            let spaced = editor.set_paragraph_geometry(typed, five, spacing).unwrap();
            let at = TextPosition { paragraph: five, byte: "Line 5".len() };
            let version = editor.insert_multi_column_break(spaced, at, 2, PageLength(0)).unwrap().version;
            let page = &editor.page_layout(version, 0..1).unwrap().pages[0];
            let run = |line: u32| page.text.iter().find(|run| run.text.trim() == format!("Line {line}"))
                .unwrap_or_else(|| panic!("Line {line}: {:?}", page.text.iter().map(|run| &run.text).collect::<Vec<_>>()))
                .baseline_y;
            // Hangul's ink tops (300 dpi): lines 4, 5, 6, 7 at 618, 727, 857, 924 (966 with 아래 간격).
            let want = [(4, 5, 109.0), (5, 6, 130.0), (6, 7, if below == 0 { 67.0 } else { 109.0 })];
            for (from, to, gap) in want {
                let gap = gap * 96.0 / 300.0;
                let found = run(to) - run(from);
                assert!((found - gap).abs() < 1.0, "spacing below {below}: line {to} {found:.2} under line {from}, Hangul {gap:.2}");
            }
        }
    }

    /// 어울림 like Hangul 2024 (12-19): on page 2 of Hangul's file an 8504 square rectangle stands
    /// at the column's left from the top of its anchor paragraph. Every line beside it — the
    /// anchor's and the next paragraphs', all saved as narrowed alike — is drawn right of it (they
    /// were drawn over it from the column's left), also after typing into the paragraph after it.
    #[test]
    fn lines_beside_an_object_are_drawn_beside_it_like_hangul() {
        let mut editor = crate::open();
        let file = editor.open_document(include_bytes!("../../../../engine/rhwp-wrap/tests/fixtures/hangul-text-wrap-hangul.hwpx")).unwrap();
        for typing in [false, true] {
            let version = if typing {
                editor.replace_text(crate::ReplaceText {
                    version: file, range: crate::TextRange { paragraph: Paragraph { section: 0, index: 2 }, bytes: 0..0 }, replacement: "가",
                }).unwrap()
            } else {
                file
            };
            let page = &editor.page_layout(version, 1..2).unwrap().pages[0];
            let runs: Vec<_> = page.text.iter().filter(|run| !run.text.trim().is_empty()).collect();
            let left = runs.iter().map(|run| run.bounds.x * 75.0).fold(f64::MAX, f64::min);
            let top = runs.iter().map(|run| run.bounds.y * 75.0).fold(f64::MAX, f64::min);
            let beside: Vec<_> = runs.iter().filter(|run| run.bounds.y * 75.0 < top + 8504.0 - 10.0).collect();
            assert!(beside.len() >= 6, "{:?}", runs.iter().map(|run| &run.text).collect::<Vec<_>>());
            for run in beside {
                assert!(run.bounds.x * 75.0 >= left + 8504.0 - 40.0, "{:?} at {} (column {left})", run.text, run.bounds.x * 75.0);
            }
        }
    }

    /// 어울림 (Hangul 2024, 12-19 `-zzzzzp`): typing six more lines into the paragraph after the
    /// anchor of the left rectangle pushes the next paragraph below the rectangle, where its lines
    /// get the column's full width back (Jueony kept its first line beside the rectangle).
    #[test]
    fn a_paragraph_pushed_below_an_object_gets_the_full_width_back() {
        let mut editor = crate::open();
        let file = editor.open_document(include_bytes!("../../../../engine/rhwp-wrap/tests/fixtures/hangul-text-wrap-hangul.hwpx")).unwrap();
        let typed = editor.replace_text(crate::ReplaceText {
            version: file, range: crate::TextRange { paragraph: Paragraph { section: 0, index: 2 }, bytes: 0..0 }, replacement: &"가나다라마바사아자차카타파하 ".repeat(6),
        }).unwrap();
        let page = &editor.page_layout(typed, 1..2).unwrap().pages[0];
        let runs: Vec<_> = page.text.iter().filter(|run| !run.text.trim().is_empty()).collect();
        let left = runs.iter().map(|run| run.bounds.x * 75.0).fold(f64::MAX, f64::min);
        let top = runs.iter().map(|run| run.bounds.y * 75.0).fold(f64::MAX, f64::min);
        let mut lines: std::collections::BTreeMap<i64, f64> = std::collections::BTreeMap::new();
        for run in runs.iter().filter(|run| run.bounds.y * 75.0 > top + 8504.0 + 10.0) {
            let first = lines.entry((run.bounds.y * 75.0).round() as i64).or_insert(f64::MAX);
            *first = first.min(run.bounds.x * 75.0);
        }
        assert!(lines.len() >= 4, "{lines:?}");
        for (y, x) in lines {
            assert!((x - left).abs() < 40.0, "line at {y} starts at {x} (column {left})");
        }
    }

    /// 평행 단 like Hangul 2024 (12-16): Ctrl+Shift+Enter after line 3 starts line 4 at the top of
    /// the same row in the second column; after line 8 in the last column it starts a new row
    /// 1134 HWPUNIT under the lowest line of the row (line 8). The kind survives saving.
    #[test]
    fn parallel_columns_lay_out_rows_like_hangul() {
        let mut editor = crate::open();
        let lines = ["Line 1", "Line 2", "Line 3Line 4", "Line 5", "Line 6", "Line 7", "Line 8Line 9", "Line 10"];
        let typed = typed_lines(&mut editor, &lines);
        let at = |index, byte| TextPosition { paragraph: Paragraph { section: 0, index }, byte };
        let two = editor.set_section_columns(typed, 0, 2, PageLength(0)).unwrap();
        let parallel = editor.set_section_column_kind(two, 0, 2).unwrap();
        let row = editor.insert_column_break(parallel, at(6, "Line 8".len())).unwrap().version;
        let rows = editor.insert_column_break(row, at(2, "Line 3".len())).unwrap().version;
        assert_eq!(editor.section_column_kind(rows, 0), Ok(2));
        let page = &editor.page_layout(rows, 0..1).unwrap().pages[0];
        let run = |line: u32| page.text.iter().find(|run| run.text.trim() == format!("Line {line}"))
            .unwrap_or_else(|| panic!("Line {line}: {:?}", page.text.iter().map(|run| &run.text).collect::<Vec<_>>()));
        assert!((run(4).bounds.y - run(1).bounds.y).abs() < 0.5 && run(4).bounds.x > run(1).bounds.x + 100.0, "line 4 tops the second column");
        assert!((run(9).bounds.x - run(1).bounds.x).abs() < 0.5, "line 9 opens a new row in the first column");
        assert!((run(9).baseline_y - run(8).baseline_y - 2134.0 / 75.0).abs() < 1.0, "the new row under line 8");
        for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            let bytes = editor.encode_document(rows, format).unwrap();
            let reopened = editor.open_document(&bytes).unwrap();
            assert_eq!(editor.section_column_kind(reopened, 0), Ok(2), "{format:?}");
        }
    }

    /// 평행 단 with a table like Hangul 2024 (12-17, private COM instance): lines 1-3, 표 만들기
    /// (four rows) in the empty paragraph under them, Ctrl+Shift+Enter at the start of the empty
    /// paragraph 표 만들기 leaves under the table (Hangul marks that paragraph and leaves no empty
    /// line), lines 4-8 in the second column, Ctrl+Shift+Enter and lines 9-10. Line 4 tops the
    /// second column and line 9 opens the new row 1134 HWPUNIT under the table's lower outer
    /// margin: 243 px under line 1 in Hangul's 150 dpi page image. The same after saving.
    #[test]
    fn parallel_columns_open_the_next_row_under_a_table_like_hangul() {
        let mut editor = crate::open();
        let typed = typed_lines(&mut editor, &["Line 1", "Line 2", "Line 3", ""]);
        let at = |index, byte| TextPosition { paragraph: Paragraph { section: 0, index }, byte };
        let two = editor.set_section_columns(typed, 0, 2, PageLength(0)).unwrap();
        let parallel = editor.set_section_column_kind(two, 0, 2).unwrap();
        let table = editor.insert_table(parallel, at(3, 0), 4, 2).unwrap();
        assert_eq!(editor.paragraph(table, Paragraph { section: 0, index: 4 }).unwrap(), "");
        let marked = editor.insert_column_break(table, at(4, 0)).unwrap().version;
        assert!(editor.paragraph(marked, Paragraph { section: 0, index: 5 }).is_err(), "no empty line is left");
        let type_lines = |editor: &mut crate::Jueony, version, index, lines: &[&str]| {
            let joined = lines.concat();
            let mut version = editor.replace_text(crate::ReplaceText {
                version, range: crate::TextRange { paragraph: Paragraph { section: 0, index }, bytes: 0..0 }, replacement: &joined,
            }).unwrap();
            let mut byte = joined.len();
            for line in lines[1..].iter().rev() {
                byte -= line.len();
                version = editor.split_paragraph(version, at(index, byte)).unwrap().version;
            }
            version
        };
        let second = type_lines(&mut editor, marked, 4, &["Line 4", "Line 5", "Line 6", "Line 7", "Line 8"]);
        let row = editor.insert_column_break(second, at(8, "Line 8".len())).unwrap().version;
        let done = type_lines(&mut editor, row, 9, &["Line 9", "Line 10"]);
        let check = |editor: &crate::Jueony, version, what: &str| {
            let page = &editor.page_layout(version, 0..1).unwrap().pages[0];
            let run = |line: u32| page.text.iter().find(|run| run.text.trim() == format!("Line {line}"))
                .unwrap_or_else(|| panic!("{what}: Line {line}: {:?}", page.text.iter().map(|run| &run.text).collect::<Vec<_>>()));
            assert!((run(4).bounds.y - run(1).bounds.y).abs() < 0.5 && run(4).bounds.x > run(1).bounds.x + 100.0, "{what}: line 4 tops the second column");
            assert!((run(9).bounds.x - run(1).bounds.x).abs() < 0.5, "{what}: line 9 opens a new row in the first column");
            let below = run(9).bounds.y - run(1).bounds.y;
            assert!((below - 243.0 * 96.0 / 150.0).abs() < 1.5, "{what}: the new row {below:.2} px under line 1");
        };
        check(&editor, done, "made");
        for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            let bytes = editor.encode_document(done, format).unwrap();
            let reopened = editor.open_document(&bytes).unwrap();
            check(&editor, reopened, &format!("{format:?}"));
        }
    }

    /// The same 평행 단 row with the table made 글자처럼 취급 in Jueony (표/셀 속성): Hangul 2024
    /// (12-17, private COM instance, `TablePropertyDialog`) opens the new row 1134 HWPUNIT under
    /// the table's line, 243 px under line 1 in its 150 dpi page image, as for the table not
    /// treated as a character (Jueony opened it 4 px higher before engine patch `-zzzf`).
    #[test]
    fn parallel_columns_open_the_next_row_under_a_table_made_a_character_like_hangul() {
        let mut editor = crate::open();
        let typed = typed_lines(&mut editor, &["Line 1", "Line 2", "Line 3", ""]);
        let at = |index, byte| TextPosition { paragraph: Paragraph { section: 0, index }, byte };
        let two = editor.set_section_columns(typed, 0, 2, PageLength(0)).unwrap();
        let parallel = editor.set_section_column_kind(two, 0, 2).unwrap();
        let table = editor.insert_table(parallel, at(3, 0), 4, 2).unwrap();
        let address = editor.tables(table, Paragraph { section: 0, index: 3 }).unwrap()[0];
        let placed = editor.set_table_placement(table, address, (true, 1)).unwrap();
        let marked = editor.insert_column_break(placed, at(4, 0)).unwrap().version;
        let mut version = editor.replace_text(crate::ReplaceText {
            version: marked, range: crate::TextRange { paragraph: Paragraph { section: 0, index: 4 }, bytes: 0..0 }, replacement: "Line 4",
        }).unwrap();
        version = editor.insert_column_break(version, at(4, "Line 4".len())).unwrap().version;
        version = editor.replace_text(crate::ReplaceText {
            version, range: crate::TextRange { paragraph: Paragraph { section: 0, index: 5 }, bytes: 0..0 }, replacement: "Line 9",
        }).unwrap();
        let want = 243.0 * 96.0 / 150.0;
        let check = |editor: &crate::Jueony, version, what: &str| {
            let page = &editor.page_layout(version, 0..1).unwrap().pages[0];
            let run = |line: u32| page.text.iter().find(|run| run.text.trim() == format!("Line {line}"))
                .unwrap_or_else(|| panic!("{what}: Line {line}: {:?}", page.text.iter().map(|run| &run.text).collect::<Vec<_>>()));
            assert!((run(9).bounds.x - run(1).bounds.x).abs() < 0.5, "{what}: line 9 opens a new row in the first column");
            let below = run(9).bounds.y - run(1).bounds.y;
            assert!((below - want).abs() < 1.5, "{what}: the new row {below:.2} px under line 1, Hangul {want:.2}");
        };
        check(&editor, version, "made");
        for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            let bytes = editor.encode_document(version, format).unwrap();
            let reopened = editor.open_document(&bytes).unwrap();
            check(&editor, reopened, &format!("{format:?}"));
        }
    }

    /// The same row with the table made 글자처럼 취급 and then given a caption (캡션 넣기) in Jueony:
    /// Hangul 2024 stands the caption on the table's line (12-17: the line 5694, with the caption
    /// 7544) and opens the new row under it, 281 px under line 1 in its 150 dpi page image (Jueony
    /// opened it the caption's height higher before engine patch `-zzzr`).
    #[test]
    fn parallel_columns_open_the_next_row_under_a_captioned_character_table_like_hangul() {
        let mut editor = crate::open();
        let typed = typed_lines(&mut editor, &["Line 1", "Line 2", "Line 3", ""]);
        let at = |index, byte| TextPosition { paragraph: Paragraph { section: 0, index }, byte };
        let two = editor.set_section_columns(typed, 0, 2, PageLength(0)).unwrap();
        let parallel = editor.set_section_column_kind(two, 0, 2).unwrap();
        let table = editor.insert_table(parallel, at(3, 0), 4, 2).unwrap();
        let address = editor.tables(table, Paragraph { section: 0, index: 3 }).unwrap()[0];
        let placed = editor.set_table_placement(table, address, (true, 1)).unwrap();
        let captioned = editor.create_table_caption(placed, address, "Caption").unwrap();
        let marked = editor.insert_column_break(captioned, at(4, 0)).unwrap().version;
        let mut version = editor.replace_text(crate::ReplaceText {
            version: marked, range: crate::TextRange { paragraph: Paragraph { section: 0, index: 4 }, bytes: 0..0 }, replacement: "Line 4",
        }).unwrap();
        version = editor.insert_column_break(version, at(4, "Line 4".len())).unwrap().version;
        version = editor.replace_text(crate::ReplaceText {
            version, range: crate::TextRange { paragraph: Paragraph { section: 0, index: 5 }, bytes: 0..0 }, replacement: "Line 9",
        }).unwrap();
        let want = 281.0 * 96.0 / 150.0;
        let check = |editor: &crate::Jueony, version, what: &str| {
            let page = &editor.page_layout(version, 0..1).unwrap().pages[0];
            let run = |line: u32| page.text.iter().find(|run| run.text.trim() == format!("Line {line}"))
                .unwrap_or_else(|| panic!("{what}: Line {line}: {:?}", page.text.iter().map(|run| &run.text).collect::<Vec<_>>()));
            assert!((run(9).bounds.x - run(1).bounds.x).abs() < 0.5, "{what}: line 9 opens a new row in the first column");
            let below = run(9).bounds.y - run(1).bounds.y;
            assert!((below - want).abs() < 1.5, "{what}: the new row {below:.2} px under line 1, Hangul {want:.2}");
        };
        check(&editor, version, "made");
        for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            let bytes = editor.encode_document(version, format).unwrap();
            let reopened = editor.open_document(&bytes).unwrap();
            check(&editor, reopened, &format!("{format:?}"));
        }
    }

    /// 표 만들기 in columns after 30 lines: Hangul 2024 (12-17, private COM instance) stores the
    /// height of the 13 rows in the first column, 16666, for a 20-row table in two 평행 columns
    /// and in two 신문 columns 2268 apart, also with the lines typed before 다단 설정 as here
    /// (12-18; before, Jueony moved the 신문 table whole to the next column).
    #[test]
    fn table_creation_in_columns_stores_hanguls_first_part_height() {
        for (kind, gap) in [(0u8, 2268u32), (2, 0)] {
            let mut editor = crate::open();
            let mut lines: Vec<String> = (1..=30).map(|line| format!("Line {line}")).collect();
            lines.push(String::new());
            let refs: Vec<&str> = lines.iter().map(String::as_str).collect();
            let typed = typed_lines(&mut editor, &refs);
            let mut version = editor.set_section_columns(typed, 0, 2, PageLength(gap)).unwrap();
            if kind != 0 {
                version = editor.set_section_column_kind(version, 0, kind).unwrap();
            }
            let anchor = Paragraph { section: 0, index: 30 };
            let made = editor.insert_table(version, TextPosition { paragraph: anchor, byte: 0 }, 20, 2).unwrap();
            let table = editor.tables(made, anchor).unwrap()[0];
            assert_eq!(editor.table_size(made, table).unwrap().1, PageLength(16_666), "kind {kind}");
        }
    }

    /// 선 그리기 문자 over "앞", a box and "뒤" makes the table in "앞"'s place and leaves "뒤"
    /// (Hangul 2024, 12-16), and a table running over two pages converts both ways.
    #[test]
    fn a_line_drawing_block_with_text_around_and_a_two_page_table_convert() {
        let mut editor = crate::open();
        let first = Paragraph { section: 0, index: 0 };
        let version = typed_lines(&mut editor, &["앞", "┌─┬─┐", "│가│나│", "└─┴─┘", "뒤"]);
        let last = Paragraph { section: 0, index: 4 };
        let converted = editor.convert_text_to_table(version, TextPosition { paragraph: first, byte: 0 },
            TextPosition { paragraph: last, byte: "뒤".len() }, &crate::TableDelimiter::LineDrawing, false).unwrap();
        let table = editor.tables(converted.version, first).unwrap()[0];
        let cell = |column| editor.cell_paragraph(converted.version, crate::CellParagraph { table, row: 0, column, paragraph: 0 }).unwrap().to_owned();
        assert_eq!([cell(0), cell(1)], ["가", "나"]);
        let texts: Vec<String> = (1..5).map(|index| editor.paragraph(converted.version, Paragraph { section: 0, index }).unwrap().to_owned()).collect();
        assert_eq!(texts, ["", "", "", "뒤"]);

        let rows: Vec<String> = (0..60).map(|row| format!("a{row}\tb{row}")).collect();
        let refs: Vec<&str> = rows.iter().map(String::as_str).collect();
        let version = typed_lines(&mut editor, &refs);
        let last = Paragraph { section: 0, index: 59 };
        let converted = editor.convert_text_to_table(version, TextPosition { paragraph: first, byte: 0 },
            TextPosition { paragraph: last, byte: rows[59].len() }, &crate::TableDelimiter::Tab, false).unwrap();
        let table = editor.tables(converted.version, first).unwrap()[0];
        // Hangul saves the height of the 50 rows on the first page (12-16): 50 × 1282.
        assert_eq!(editor.table_size(converted.version, table).unwrap().1, crate::PageLength(64100));
        let text = editor.convert_table_to_delimited_text(converted.version, table, crate::TableDelimiter::Tab).unwrap();
        assert_eq!(text.caret, TextPosition { paragraph: last, byte: rows[59].len() });
        assert_eq!(editor.paragraph(text.version, last).unwrap(), rows[59]);
    }

    /// Tables running over two pages keep the height Hangul 2024 saves (12-16): that of their
    /// rows on the first page, 64100 for 60 rows of 1282 at the top of a page, whether 표 만들기
    /// or 문자열을 표로 made them. A table on one page keeps all its rows' height.
    #[test]
    fn tables_over_two_pages_keep_hanguls_first_page_height() {
        let mut editor = crate::open();
        let first = Paragraph { section: 0, index: 0 };
        let rows: Vec<String> = (0..60).map(|row| format!("a{row}\tb{row}")).collect();
        let refs: Vec<&str> = rows.iter().map(String::as_str).collect();
        let version = typed_lines(&mut editor, &refs);
        let converted = editor.convert_text_to_table(version, TextPosition { paragraph: first, byte: 0 },
            TextPosition { paragraph: Paragraph { section: 0, index: 59 }, byte: rows[59].len() }, &crate::TableDelimiter::Tab, false).unwrap();
        let table = editor.tables(converted.version, first).unwrap()[0];
        assert_eq!(editor.table_size(converted.version, table).unwrap().1, PageLength(64_100));

        for (count, height) in [(60, 64_100), (40, 40 * 1282)] {
            let blank = editor.create_document().unwrap();
            // 표 만들기 (Ctrl+N,T) makes its table through the width-taking creation.
            let made = editor.insert_table_with_width(blank, TextPosition { paragraph: first, byte: 0 }, count, 1, PageLength(41_954)).unwrap();
            assert_eq!(editor.table_size(made.version, made.table).unwrap().1, PageLength(height), "{count} rows");
        }

        // 표 만들기 after five lines: Hangul 2024 (12-16) stored 56408, rows 1-44, for its tables after
        // five lines (90×3 표 만들기, 60 rows of 문자열을 표로); Jueony too since 12-17.
        let lines = typed_lines(&mut editor, &["before 1", "before 2", "before 3", "before 4", "before 5"]);
        let made = editor.insert_table_with_width(lines, TextPosition { paragraph: Paragraph { section: 0, index: 4 }, byte: 8 }, 60, 1, PageLength(41_954)).unwrap();
        assert_eq!(editor.table_size(made.version, made.table).unwrap().1, PageLength(56_408));

        // 줄 추가 carrying a 40-row table over the page (Hangul 2024, 12-16: 40 + 20 rows → 64100).
        let blank = editor.create_document().unwrap();
        let made = editor.insert_table_with_width(blank, TextPosition { paragraph: first, byte: 0 }, 40, 2, PageLength(41_954)).unwrap();
        let mut version = made.version;
        for row in 40..60 {
            version = editor.insert_table_row(version, made.table, row).unwrap().version;
        }
        assert_eq!(editor.table_size(version, made.table).unwrap().1, PageLength(64_100));

        // 표 붙이기 of Hangul's own 60×2 table cut at row 31, the second table in the next
        // paragraph: Hangul's joined table is 64100 tall (12-16), and so is Jueony's.
        let split = editor.open_document(include_bytes!("../../../../engine/rhwp-wrap/tests/fixtures/hangul-table-split-sixty-at-thirty-one.hwp")).unwrap();
        let front = editor.tables(split, first).unwrap()[0];
        let rear = editor.tables(split, Paragraph { section: 0, index: 1 }).unwrap()[0];
        assert!(editor.can_join_table_with_next(split, front, rear));
        let joined = editor.join_table_with_next(split, front, rear).unwrap();
        assert_eq!(editor.table_size(joined, front).unwrap().1, PageLength(64_100));
        let undone = editor.undo(joined).unwrap();
        assert_eq!(editor.table_size(undone, front).unwrap().1, PageLength(38_460));
    }

    /// 표 나누기 (Ctrl+N,A) of Hangul's own 60×2 table over two pages (12-17): Hangul splits above
    /// any row but the first, puts the second table in the very next paragraph and stores the
    /// first table as tall as its rows (31 rows → 30 rows, 38460) and the second one as tall as its
    /// part on page 1 (20 rows, 25640; since 12-17 the second table starts right below the first
    /// one as in Hangul, -zzt). One 되돌리기 brings the table back. Both tables are read back the
    /// same from HWP and HWPX, and the tables stand where Hangul's own split file draws them.
    #[test]
    fn a_table_over_two_pages_splits_like_hangul_in_one_step() {
        let mut editor = crate::open();
        let first = Paragraph { section: 0, index: 0 };
        let opened = editor.open_document(include_bytes!("../../../../engine/rhwp-wrap/tests/fixtures/hangul-table-join-thirty-thirty.hwp")).unwrap();
        let front = editor.tables(opened, first).unwrap()[0];
        assert!(editor.split_table_at_row(opened, front, 0).is_err());
        let (split, rear) = editor.split_table_at_row(opened, front, 30).unwrap();
        assert_eq!(split.revision, opened.revision + 1);
        assert_eq!(rear.anchor, Paragraph { section: 0, index: 1 });
        assert_eq!(editor.table_size(split, front).unwrap().1, PageLength(38_460));
        assert_eq!(editor.table_size(split, rear).unwrap().1, PageLength(25_640));
        let hangul = editor.open_document(include_bytes!("../../../../engine/rhwp-wrap/tests/fixtures/hangul-table-split-sixty-at-thirty-one.hwp")).unwrap();
        let boxes = |editor: &crate::Jueony, version: crate::DocumentVersion| editor.page_layout(version, 0..2).unwrap().pages.iter()
            .map(|page| page.tables.iter().map(|rect| (rect.x, rect.y, rect.height)).collect::<Vec<_>>()).collect::<Vec<_>>();
        let (ours, theirs) = (boxes(&editor, split), boxes(&editor, hangul));
        assert_eq!(ours.len(), theirs.len());
        for (page, (a, b)) in ours.iter().zip(&theirs).enumerate() {
            assert_eq!(a.len(), b.len(), "page {page}");
            assert!(a.iter().zip(b).all(|(a, b)| (a.0 - b.0).abs() < 0.01 && (a.1 - b.1).abs() < 0.01 && (a.2 - b.2).abs() < 0.01),
                "page {page}: {a:?} vs Hangul {b:?}");
        }
        for format in [crate::DocumentFormat::Hwp, crate::DocumentFormat::Hwpx] {
            let mut reader = crate::open();
            let saved = reader.open_document(&editor.encode_document(split, format).unwrap()).unwrap();
            assert_eq!(reader.tables(saved, rear.anchor).unwrap(), vec![rear], "{format:?}");
            assert_eq!(reader.table_size(saved, front).unwrap().1, PageLength(38_460), "{format:?}");
        }
        let undone = editor.undo(split).unwrap();
        assert_eq!(editor.table_size(undone, front).unwrap().1, PageLength(64_100));
        assert!(editor.tables(undone, rear.anchor).map_or(true, |tables| tables.is_empty()));
    }

    /// 글자 바꾸기 through the editor: the fixture's paragraphs 1..=6 hold the same line, which
    /// Hangul 2024 converted with 대문자/소문자 바꾸기's six ways in order (12-14), paragraph 16
    /// with 전각/반각 바꾸기's defaults and paragraph 24 with 히라가나를 가타카나로. Jueony gives the same
    /// text, keeps the bold word bold, and one 되돌리기 brings a conversion back.
    #[test]
    fn character_conversion_matches_hangul_and_undoes() {
        const SOURCE: &[u8] = include_bytes!("../../tests/fixtures/char-convert-source.hwpx");
        const HANGUL: &[u8] = include_bytes!("../../tests/fixtures/char-convert-hangul.hwpx");
        let mut editor = crate::open();
        let source = editor.open_document(SOURCE).unwrap();
        let hangul = editor.open_document(HANGUL).unwrap();
        let mut version = source;
        let conversions = (1..=6).map(|index| (index, crate::CharacterConversion::Case(index as u8 - 1)))
            .chain([(16, crate::CharacterConversion::Width { full: false, targets: 0b111 }),
                (24, crate::CharacterConversion::Kana { katakana: true })]);
        for (index, conversion) in conversions {
            let paragraph = Paragraph { section: 0, index };
            let end = editor.paragraph(version, paragraph).unwrap().len();
            let before = editor.paragraph(version, paragraph).unwrap().to_owned();
            let converted = editor.convert_characters(version, TextPosition { paragraph, byte: 0 }, TextPosition { paragraph, byte: end }, conversion).unwrap();
            assert_ne!(converted, version, "{conversion:?}");
            assert_eq!(editor.paragraph(converted, paragraph).unwrap(), editor.paragraph(hangul, paragraph).unwrap(), "{conversion:?}");
            // "hello " then the bold "wORLD": the bold stays on the same five letters.
            if index <= 6 {
                let bold = |version, byte| editor.body_character_format_at(version, TextPosition { paragraph, byte }).unwrap().weight
                    == crate::FontWeight::Bold;
                assert!(!bold(converted, 2) && bold(converted, 8) && !bold(converted, 12), "{conversion:?}");
            }
            let undone = editor.undo(converted).unwrap();
            assert_eq!(editor.paragraph(undone, paragraph).unwrap(), before);
            version = editor.redo(undone).unwrap();
            assert_eq!(editor.paragraph(version, paragraph).unwrap(), editor.paragraph(hangul, paragraph).unwrap());
        }
        let paragraph = Paragraph { section: 0, index: 24 };
        let again = editor.convert_characters(version, TextPosition { paragraph, byte: 0 },
            TextPosition { paragraph, byte: 3 }, crate::CharacterConversion::Kana { katakana: true }).unwrap();
        assert_eq!(again, version, "nothing left to change keeps the version");
    }

    /// 글자 바꾸기 in a 각주 box (Hangul 2024 converts a block in a note being edited, 12-16): the
    /// box's text replaces the note's characters one for one as one edit that one 되돌리기 brings
    /// back, Hangul's own width pairs included.
    #[test]
    fn note_character_conversion_is_one_undo_step() {
        use crate::note_editing::{BodyNoteKind, ReplaceBodyNoteText};
        let mut editor = crate::open();
        let blank = editor.create_document().unwrap();
        let first = Paragraph { section: 0, index: 0 };
        let typed = editor.replace_text(crate::ReplaceText {
            version: blank, range: crate::TextRange { paragraph: first, bytes: 0..0 }, replacement: "body",
        }).unwrap();
        let created = editor.add_body_note(typed, TextPosition { paragraph: first, byte: 4 }, BodyNoteKind::Footnote).unwrap();
        let address = created.address;
        assert_eq!(editor.body_notes(created.version, first).unwrap(), [address]);
        let prefix = editor.body_note_text(created.version, address).unwrap().to_owned();
        let end = prefix.len();
        let written = editor.replace_body_note_text(ReplaceBodyNoteText {
            version: created.version, address, bytes: end..end, replacement: "note \u{2018}abc\u{2019} \u{300E}x\u{300F}",
        }).unwrap().version;
        let wide = format!("{prefix}ｎｏｔｅ　\u{A850}ａｂｃ\u{A851}　\u{300E}ｘ\u{300F}");
        let converted = editor.replace_body_note_characters(written, address, &wide).unwrap();
        assert_ne!(converted, written);
        assert_eq!(editor.body_note_text(converted, address).unwrap(), wide);
        assert_eq!(editor.replace_body_note_characters(converted, address, &wide).unwrap(), converted, "nothing to change");
        assert!(editor.replace_body_note_characters(converted, address, "short").is_err());
        let undone = editor.undo(converted).unwrap();
        assert_eq!(editor.body_note_text(undone, address).unwrap(), format!("{prefix}note \u{2018}abc\u{2019} \u{300E}x\u{300F}"));
    }

    /// 글자 바꾸기 in a table (Hangul 2024, 12-14): a block in one cell paragraph, and every cell
    /// of an F5 block, each change as one edit that one 되돌리기 brings back.
    #[test]
    fn cell_character_conversion_is_one_undo_step() {
        let mut editor = crate::open();
        let blank = editor.create_document().unwrap();
        let first = Paragraph { section: 0, index: 0 };
        let mut version = editor.insert_table(blank, TextPosition { paragraph: first, byte: 0 }, 2, 2).unwrap();
        let table = (0..3).find_map(|index| editor.tables(version, Paragraph { section: 0, index }).ok()?.first().copied()).unwrap();
        let cell = |row, column| crate::CellParagraph { table, row, column, paragraph: 0 };
        for (row, column, replacement) in [(0, 0, "abc one"), (0, 1, "ghi"), (1, 0, "jkl"), (1, 1, "mno")] {
            let range = crate::CellTextRange { paragraph: cell(row, column), bytes: 0..0 };
            version = editor.replace_cell_text(crate::ReplaceCellText { version, range, replacement }).unwrap().version;
        }
        let read = |editor: &crate::Jueony, version| [(0, 0), (0, 1), (1, 0), (1, 1)]
            .map(|(row, column)| editor.cell_paragraph(version, cell(row, column)).unwrap().to_owned());
        let text = crate::CellConversionSpan::Text(crate::CellTextRange { paragraph: cell(0, 0), bytes: 4..7 });
        let converted = editor.convert_cell_characters(version, &text, crate::CharacterConversion::Case(0)).unwrap();
        assert_eq!(read(&editor, converted), ["abc ONE", "ghi", "jkl", "mno"]);
        let version = editor.undo(converted).unwrap();
        assert_eq!(read(&editor, version), ["abc one", "ghi", "jkl", "mno"]);
        let block = crate::CellConversionSpan::Block { table, first: (1, 1), last: (0, 1) };
        let converted = editor.convert_cell_characters(version, &block, crate::CharacterConversion::Width { full: true, targets: 0b10 }).unwrap();
        assert_eq!(read(&editor, converted), ["abc one", "ｇｈｉ", "jkl", "ｍｎｏ"]);
        let version = editor.undo(converted).unwrap();
        assert_eq!(read(&editor, version), ["abc one", "ghi", "jkl", "mno"]);
        let unchanged = editor.convert_cell_characters(version, &block, crate::CharacterConversion::Kana { katakana: true }).unwrap();
        assert_eq!(unchanged, version, "nothing to change keeps the version");
    }

    /// 표 만들기 with 높이 and 글자처럼 취급 in two columns (newspaper and parallel): Hangul 2024
    /// takes the dialog's choices there, and so does Jueony, 단에 맞춤 filling the column.
    #[test]
    fn table_creation_with_layout_is_made_in_columns() {
        for kind in [0u8, 2] {
            let mut editor = crate::open();
            let blank = editor.create_document().unwrap();
            let first = Paragraph { section: 0, index: 0 };
            let at = TextPosition { paragraph: first, byte: 0 };
            assert_eq!(editor.table_column_width_at(blank, first), Ok(PageLength(42_520)));
            let two = editor.set_section_columns(blank, 0, 2, PageLength(2268)).unwrap();
            let columns = if kind == 0 { two } else { editor.set_section_column_kind(two, 0, kind).unwrap() };
            let column = editor.table_column_width_at(columns, first).unwrap();
            assert_eq!(column, PageLength((42_520 - 2268) / 2), "kind {kind}");
            let placement = crate::TablePlacement { treat_as_char: true, ..crate::TablePlacement::default() };
            assert_eq!(editor.insert_table_with_layout(columns, at, 2, 2, column, Some(PageLength(4_000)), placement).err(),
                Some(DocumentError::InvalidTableWidth), "kind {kind}");
            let created = editor.insert_table_with_layout(
                columns, at, 3, 2, PageLength(column.0 - 566), Some(PageLength(6_000)), placement,
            ).unwrap_or_else(|error| panic!("kind {kind}: {error:?}"));
            assert_eq!(created.width, PageLength(column.0 - 566), "kind {kind}");
            let page = &editor.page_layout(created.version, 0..1).unwrap().pages[0];
            let cells: Vec<_> = page.table_cells.iter().filter(|cell| cell.table == created.table).collect();
            assert_eq!(cells.len(), 6, "kind {kind}");
            assert!(cells.iter().all(|cell| (cell.bounds.height - 2_000.0 / 75.0).abs() < 0.1), "kind {kind}");
        }
    }

    /// 표 만들기 with 높이 over two columns after 30 lines stores the first column's rows, as
    /// Hangul 2024 does (12-18: 20 rows of 2282 → 15974, 7 rows; before, all 20 rows, 45640).
    #[test]
    fn table_creation_with_height_in_columns_stores_hanguls_first_part_height() {
        for (kind, gap) in [(0u8, 2268u32), (2, 0)] {
            let mut editor = crate::open();
            let mut lines: Vec<String> = (1..=30).map(|line| format!("Line {line}")).collect();
            lines.push(String::new());
            let refs: Vec<&str> = lines.iter().map(String::as_str).collect();
            let typed = typed_lines(&mut editor, &refs);
            let mut version = editor.set_section_columns(typed, 0, 2, PageLength(gap)).unwrap();
            if kind != 0 {
                version = editor.set_section_column_kind(version, 0, kind).unwrap();
            }
            let anchor = Paragraph { section: 0, index: 30 };
            let width = PageLength(editor.table_column_width_at(version, anchor).unwrap().0 - 566);
            let created = editor.insert_table_with_layout(version, TextPosition { paragraph: anchor, byte: 0 }, 20, 2, width,
                Some(PageLength(20 * 2282)), crate::TablePlacement::default()).unwrap_or_else(|error| panic!("kind {kind}: {error:?}"));
            // The size commands take the table storing its first part (15974) as Hangul's 표/셀
            // 속성 does (12-18), and the first part holds Hangul's 7 rows of 2282.
            assert_eq!(editor.table_size(created.version, created.table).unwrap(), (width, PageLength(15_974)), "kind {kind}");
            let page = &editor.page_layout(created.version, 0..1).unwrap().pages[0];
            let cells: Vec<_> = page.table_cells.iter().filter(|cell| cell.table == created.table).collect();
            let left = cells.iter().map(|cell| cell.bounds.x).fold(f64::INFINITY, f64::min);
            let first_part = cells.iter().filter(|cell| cell.bounds.x < left + 280.0).count();
            assert_eq!(first_part, 14, "kind {kind}");
            assert!(cells.iter().all(|cell| (cell.bounds.height - 2282.0 / 75.0).abs() < 0.1), "kind {kind}");
        }
    }

    /// 표 만들기 taller than a page: Hangul 2024 makes it at once over pages (a 90-row table filled
    /// two pages, 12-13), and so does Jueony, the saved files keeping both pages.
    #[test]
    fn new_body_table_taller_than_a_page_is_made_over_pages_like_hangul() {
        let mut editor = crate::open();
        let blank = editor.create_document().unwrap();
        let at = TextPosition { paragraph: Paragraph { section: 0, index: 0 }, byte: 0 };
        let created = editor.insert_table_with_layout(
            blank, at, 90, 3, PageLength(41_952), None, crate::TablePlacement::default(),
        ).unwrap();
        let layout = editor.page_layout(created.version, 0..2).unwrap();
        assert_eq!(layout.total_pages, 2);
        assert!(layout.pages.iter().all(|page| page.table_cells.iter().any(|cell| cell.table == created.table)));
        for format in [crate::DocumentFormat::Hwp, crate::DocumentFormat::Hwpx] {
            let bytes = editor.encode_document(created.version, format).unwrap();
            let reopened = editor.open_document(&bytes).unwrap();
            assert_eq!(editor.page_layout(reopened, 0..2).unwrap().pages, layout.pages, "{format:?}");
        }
    }

    /// 나누지 않음 table taller than the body with 쪽 영역 안으로 제한 off (Hangul 2024, 12-14): the
    /// table stands whole at its anchor on page 1 below "before 30", running past the paper, and
    /// "end" opens page 2; with only the empty end paragraph after the table, that paragraph opens
    /// page 2 on its own. Hangul's saved files show so in Jueony, also after a save.
    #[test]
    fn unsplit_flow_off_table_taller_than_a_page_stays_at_its_anchor_like_hangul() {
        for (bytes, tables, first_after) in [
            (&include_bytes!("../../tests/fixtures/long-table-unsplit-flow0-mid.hwpx")[..], &[1usize, 0, 0][..], Some("end")),
            (&include_bytes!("../../tests/fixtures/long-table-unsplit-flow0-empty-end.hwpx")[..], &[1usize, 0][..], None),
        ] {
            let mut editor = crate::open();
            let opened = editor.open_document(bytes).unwrap();
            let total = editor.page_layout(opened, 0..1).unwrap().total_pages;
            let layout = editor.page_layout(opened, 0..total).unwrap();
            let counts: Vec<usize> = layout.pages.iter().map(|page| page.tables.len()).collect();
            assert_eq!(counts, tables);
            let table = layout.pages[0].tables[0];
            let last_before = layout.pages[0].text.iter().filter(|run| run.text.starts_with("before")).last().unwrap();
            assert!(table.y > last_before.bounds.y && table.y + table.height > layout.pages[0].size.height, "{table:?}");
            let first = layout.pages[1].text.iter().map(|run| run.text.trim()).find(|text| !text.is_empty());
            assert_eq!(first, first_after);
            let bytes = editor.encode_document(opened, crate::DocumentFormat::Hwpx).unwrap();
            let reopened = editor.open_document(&bytes).unwrap();
            assert_eq!(editor.page_layout(reopened, 0..total).unwrap().pages, layout.pages);
        }
    }

    /// 나누지 않음 tables taller than the body in the shapes measured on 12-15 (Hangul 2024): with
    /// text after the table the table moves whole to page 2 (쪽 영역 안으로 제한 on) or stays at its
    /// anchor with the text opening page 2 (off); a top caption moves or stays with it; a cell
    /// footnote stands on the anchor line's page. Hangul's saved files show so in Jueony, also
    /// after a save.
    #[test]
    fn unsplit_table_taller_than_a_page_with_text_after_it_a_caption_or_a_footnote_lays_out_like_hangul() {
        let fixtures: [(&[u8], [usize; 3], &str, &str); 4] = [
            (include_bytes!("../../tests/fixtures/long-table-unsplit-90rows-trail.hwpx"), [0, 1, 0], "trail", "after 35"),
            (include_bytes!("../../tests/fixtures/long-table-unsplit-flow0-trail.hwpx"), [1, 0, 0], "before 5", "after 40"),
            (include_bytes!("../../tests/fixtures/long-table-unsplit-90rows-caption-top.hwpx"), [0, 1, 0], "after 34", "after 35"),
            (include_bytes!("../../tests/fixtures/long-table-unsplit-90rows-footnote.hwpx"), [0, 1, 0], "note", "after 34"),
        ];
        for (bytes, tables, on_first, opens_third) in fixtures {
            let mut editor = crate::open();
            let opened = editor.open_document(bytes).unwrap();
            let total = editor.page_layout(opened, 0..1).unwrap().total_pages;
            assert_eq!(total, 3, "{on_first}");
            let layout = editor.page_layout(opened, 0..total).unwrap();
            let counts: Vec<usize> = layout.pages.iter().map(|page| page.tables.len()).collect();
            assert_eq!(counts, tables, "{on_first}");
            let table = layout.pages.iter().find_map(|page| page.tables.first().map(|table| (*table, page.size.height))).unwrap();
            assert!(table.0.y + table.0.height > table.1, "{table:?}");
            assert!(layout.pages[0].text.iter().any(|run| run.text.trim() == on_first), "{on_first}");
            let first = layout.pages[2].text.iter().map(|run| run.text.trim()).find(|text| !text.is_empty());
            assert_eq!(first, Some(opens_third), "{on_first}");
            let bytes = editor.encode_document(opened, crate::DocumentFormat::Hwpx).unwrap();
            let reopened = editor.open_document(&bytes).unwrap();
            assert_eq!(editor.page_layout(reopened, 0..total).unwrap().pages, layout.pages, "{on_first}");
        }
    }

    /// 나누지 않음 tables in two and three columns (Hangul 2024, 12-15 and 12-16): with 쪽 영역 안으로
    /// 제한 on, a table taller than a column, or one that misses the rest of its column, moves to
    /// the top of the next column (the first column of the next page from the last column) and the
    /// text after it fills the anchor's column first; with it off the table stands at its anchor
    /// and the text after it starts the next column. Hangul's saved files show so in Jueony, also
    /// after a save: `pages` gives, per page, the table's column (or none) and the column of the
    /// named line.
    #[test]
    fn unsplit_tables_in_columns_lay_out_like_hangul() {
        let fixtures: [(&[u8], usize, &[Option<usize>], &str, usize, usize); 6] = [
            (include_bytes!("../../tests/fixtures/long-table-unsplit-2col.hwpx"), 2, &[Some(1), None], "after 35", 1, 0),
            (include_bytes!("../../tests/fixtures/long-table-unsplit-3col.hwpx"), 3, &[Some(1)], "after 35", 0, 2),
            (include_bytes!("../../tests/fixtures/long-table-unsplit-2col-last.hwpx"), 2, &[None, Some(0)], "after 35", 1, 1),
            (include_bytes!("../../tests/fixtures/long-table-unsplit-flow0-2col.hwpx"), 2, &[Some(0), None], "end", 0, 1),
            (include_bytes!("../../tests/fixtures/table-unsplit-30rows-2col.hwpx"), 2, &[Some(1), None], "after 10", 0, 1),
            (include_bytes!("../../tests/fixtures/table-unsplit-30rows-flow0-2col.hwpx"), 2, &[Some(0), None], "end", 0, 1),
        ];
        for (bytes, count, tables, line, line_page, line_column) in fixtures {
            let mut editor = crate::open();
            let opened = editor.open_document(bytes).unwrap();
            let total = editor.page_layout(opened, 0..1).unwrap().total_pages;
            let layout = editor.page_layout(opened, 0..total).unwrap();
            assert_eq!(layout.pages.len(), tables.len(), "{line}");
            let column_of = |width: f64, x: f64| {
                let (left, right) = (113.0, width - 113.0);
                (((x + 1.0 - left) / ((right - left) / count as f64)).floor().max(0.0) as usize).min(count - 1)
            };
            for (page, table) in layout.pages.iter().zip(tables) {
                assert_eq!(page.tables.first().map(|rect| column_of(page.size.width, rect.x)), *table, "{line}");
            }
            let page = &layout.pages[line_page];
            let run = page.text.iter().find(|run| run.text.trim() == line).unwrap_or_else(|| panic!("{line}"));
            assert_eq!(column_of(page.size.width, run.bounds.x), line_column, "{line}");
            let bytes = editor.encode_document(opened, crate::DocumentFormat::Hwpx).unwrap();
            let reopened = editor.open_document(&bytes).unwrap();
            assert_eq!(editor.page_layout(reopened, 0..total).unwrap().pages, layout.pages, "{line}");
        }
    }

    /// 나누지 않음 tables taller than a page with another object in the anchor paragraph, two such
    /// tables, and anchor text with a cell footnote (Hangul 2024, 12-15 and 12-17): Hangul's saved
    /// files show in Jueony with Hangul's pages, also after a save. `tables` gives each page's
    /// table count, `line` the first line of the page after the table (`line_page`).
    #[test]
    fn unsplit_tables_with_companions_lay_out_like_hangul() {
        let fixtures: [(&[u8], &[usize], &str, usize); 7] = [
            (include_bytes!("../../tests/fixtures/long-table-unsplit-90rows-small.hwpx"), &[1, 1, 0], "after 34", 2),
            (include_bytes!("../../tests/fixtures/long-table-unsplit-flow0-small.hwpx"), &[2, 0, 0], "after 40", 2),
            (include_bytes!("../../tests/fixtures/long-table-unsplit-90rows-float-picture.hwpx"), &[0, 1, 0], "after 29", 2),
            (include_bytes!("../../tests/fixtures/long-table-unsplit-flow0-lead-footnote.hwpx"), &[1, 0, 0], "after 39", 2),
            (include_bytes!("../../tests/fixtures/long-table-unsplit-twin.hwpx"), &[0, 1, 1, 0], "after 34", 3),
            (include_bytes!("../../tests/fixtures/long-table-unsplit-90rows-tac-picture.hwpx"), &[0, 1, 0], "after 30", 2),
            (include_bytes!("../../tests/fixtures/long-table-unsplit-flow0-tac-picture.hwpx"), &[1, 0, 0], "end", 1),
        ];
        for (bytes, tables, line, line_page) in fixtures {
            let mut editor = crate::open();
            let opened = editor.open_document(bytes).unwrap();
            let total = editor.page_layout(opened, 0..1).unwrap().total_pages;
            let layout = editor.page_layout(opened, 0..total).unwrap();
            let counts: Vec<usize> = layout.pages.iter().map(|page| page.tables.len()).collect();
            assert_eq!(counts, tables, "{line}");
            let first = layout.pages[line_page].text.iter().find(|run| ["before", "lead", "end", "after"].iter().any(|word| run.text.trim().starts_with(word)));
            assert_eq!(first.map(|run| run.text.trim()), Some(line), "{line}");
            let bytes = editor.encode_document(opened, crate::DocumentFormat::Hwpx).unwrap();
            let reopened = editor.open_document(&bytes).unwrap();
            assert_eq!(editor.page_layout(reopened, 0..total).unwrap().pages, layout.pages, "{line}");
        }
    }

    /// Split tables taller than a column in two and three columns and the two-column unsplit
    /// cases left from 12-17 (Hangul 2024, 12-17): Hangul's saved files show in Jueony with
    /// Hangul's columns, also after a save. `tables` gives each page's table pieces, `line` a
    /// line with the page and column it stands in.
    #[test]
    fn big_tables_in_columns_lay_out_like_hangul() {
        let fixtures: [(&[u8], usize, &[usize], &str, usize, usize); 14] = [
            (include_bytes!("../../tests/fixtures/long-table-split-2col.hwpx"), 2, &[2, 0], "end", 0, 1),
            (include_bytes!("../../tests/fixtures/long-table-split-header-2col.hwpx"), 2, &[2, 0], "after 3", 1, 0),
            (include_bytes!("../../tests/fixtures/long-table-split-3col.hwpx"), 3, &[2, 0], "after 4", 0, 2),
            (include_bytes!("../../tests/fixtures/long-table-split-table-tall-2col.hwpx"), 2, &[2, 1], "after 31", 1, 1),
            (include_bytes!("../../tests/fixtures/long-table-unsplit-twin-2col.hwpx"), 2, &[1, 1], "after 34", 1, 1),
            (include_bytes!("../../tests/fixtures/long-table-unsplit-flow0-lead-2col.hwpx"), 2, &[1, 0], "after 40", 1, 0),
            (include_bytes!("../../tests/fixtures/long-table-split-flow0-2col.hwpx"), 2, &[1, 1], "after 41", 1, 0),
            (include_bytes!("../../tests/fixtures/long-table-split-flow0-3col.hwpx"), 3, &[1, 1], "after 41", 0, 2),
            (include_bytes!("../../tests/fixtures/long-table-split-flow0-2col-last.hwpx"), 2, &[1, 1, 0], "after 41", 1, 1),
            (include_bytes!("../../tests/fixtures/long-table-split-flow0-lead-2col.hwpx"), 2, &[1, 1], "lead", 0, 1),
            (include_bytes!("../../tests/fixtures/long-table-split-flow0-lead-3col.hwpx"), 3, &[1, 1], "after 40", 0, 2),
            (include_bytes!("../../tests/fixtures/long-table-split-flow0-lead-2col-last.hwpx"), 2, &[1, 1, 0], "lead", 1, 0),
            // Hangul ends the second page's last column at "after 43" (12-17, its stale line positions
            // and the file Hangul saved again from it).
            (include_bytes!("../../tests/fixtures/long-table-split-flow0-lead-2col-last.hwpx"), 2, &[1, 1, 0], "after 44", 2, 0),
            (include_bytes!("../../tests/fixtures/long-table-split-flow0-lead-2col-last-hangul-resaved.hwpx"), 2, &[1, 1, 0], "after 44", 2, 0),
        ];
        for (bytes, count, tables, line, line_page, line_column) in fixtures {
            let mut editor = crate::open();
            let opened = editor.open_document(bytes).unwrap();
            let total = editor.page_layout(opened, 0..1).unwrap().total_pages;
            let layout = editor.page_layout(opened, 0..total).unwrap();
            let counts: Vec<usize> = layout.pages.iter().map(|page| page.tables.len()).collect();
            assert_eq!(counts, tables, "{line}");
            let column_of = |width: f64, x: f64| {
                let (left, right) = (113.0, width - 113.0);
                (((x + 1.0 - left) / ((right - left) / count as f64)).floor().max(0.0) as usize).min(count - 1)
            };
            let page = &layout.pages[line_page];
            let run = page.text.iter().find(|run| run.text.trim() == line).unwrap_or_else(|| panic!("{line}"));
            assert_eq!(column_of(page.size.width, run.bounds.x), line_column, "{line}");
            let bytes = editor.encode_document(opened, crate::DocumentFormat::Hwpx).unwrap();
            let reopened = editor.open_document(&bytes).unwrap();
            assert_eq!(editor.page_layout(reopened, 0..total).unwrap().pages, layout.pages, "{line}");
        }
    }

    /// 그림 글머리표: the page paints the bullet's stored picture as an owner-less picture (a
    /// paragraph head, never selected), in both of Hangul's files; check and plain bullets add none.
    #[test]
    fn image_bullet_pictures_are_painted_without_an_owner() {
        for bytes in [
            &include_bytes!("../../../../engine/rhwp-wrap/tests/fixtures/hangul-image-check-bullets.hwp")[..],
            &include_bytes!("../../../../engine/rhwp-wrap/tests/fixtures/hangul-image-check-bullets.hwpx")[..],
        ] {
            let mut editor = crate::open();
            let document = editor.open_document(bytes).unwrap();
            let layout = editor.page_layout(document, 0..1).unwrap();
            let bullets: Vec<_> = layout.pages[0].pictures.iter().filter(|picture| picture.owner.is_none()).collect();
            let [bullet] = bullets.as_slice() else { panic!("one bullet picture, got {}", bullets.len()) };
            assert!(bullet.inline && bullet.png.starts_with(b"\x89PNG"));
            assert!((bullet.bounds.width - bullet.bounds.height).abs() < 0.01, "a square of the font size: {:?}", bullet.bounds);
        }
    }

    #[test]
    fn layout_failure_maps_to_engine_failure() {
        assert_eq!(layout_error(LayoutDocumentError::LayoutFailed), DocumentError::EngineFailure);
    }

    /// R04: every wrapper error the adapter receives becomes one Jueony error. A missing target is
    /// an invalid range or page, content the build cannot handle is unsupported, and a failed
    /// update or recovery is an engine failure. A change to one mapping fails here first.
    #[test]
    fn every_wrapper_error_translates_to_its_jueony_error() {
        use DocumentError as D;
        for (error, expected) in [
            (OpenDocumentError::UnsupportedFormat, D::Unsupported), (OpenDocumentError::ProtectedDocument, D::ProtectedDocument),
            (OpenDocumentError::InvalidDocument, D::InvalidDocument), (OpenDocumentError::OpenFailed, D::EngineFailure),
        ] { assert_eq!(open_error(error), expected); }
        for (error, expected) in [
            (EncodeDocumentError::ContentLoss, D::ContentLoss), (EncodeDocumentError::SerializationFailed, D::EngineFailure),
        ] { assert_eq!(encode_error(error), expected); }
        for (error, expected) in [
            (LayoutDocumentError::InvalidPageRange, D::InvalidPageRange), (LayoutDocumentError::LayoutFailed, D::EngineFailure),
        ] { assert_eq!(layout_error(error), expected); }
        for error in [ReadDocumentError::ParagraphNotFound, ReadDocumentError::InvalidRange] {
            assert_eq!(read_error(error), D::InvalidRange);
        }
        {
            use EditDocumentError::*;
            for (error, expected) in [
                (ParagraphNotFound, D::InvalidRange), (InvalidRange, D::InvalidRange), (InvalidTableSize, D::InvalidRange),
                (UnsupportedContent, D::Unsupported), (EditFailed, D::EngineFailure), (RecoveryFailed, D::EngineFailure),
            ] { assert_eq!(edit_error(error), expected); }
        }
        {
            use rhwp_wrap::PictureError::*;
            for (error, expected) in [
                (ParagraphNotFound, D::InvalidRange), (PictureNotFound, D::InvalidRange), (InvalidPosition, D::InvalidRange),
                (InvalidPng, D::InvalidImage), (ImageLoadFailed, D::InvalidImage), (ImageLimit, D::ImageLimit),
                (InvalidSize, D::InvalidPageGeometry), (UnsupportedContent, D::Unsupported),
                (UpdateFailed, D::EngineFailure), (RecoveryFailed, D::EngineFailure),
            ] { assert_eq!(picture_error(error), expected); }
        }
        {
            use rhwp_wrap::BodyNoteError::*;
            for (error, expected) in [
                (BodyNotFound, D::InvalidRange), (NoteNotFound, D::InvalidRange), (InvalidRange, D::InvalidRange),
                (UnsupportedContent, D::Unsupported), (UpdateFailed, D::EngineFailure), (RecoveryFailed, D::EngineFailure),
            ] { assert_eq!(note_error(error), expected); }
        }
        {
            use rhwp_wrap::BodyFieldError::*;
            for (error, expected) in [
                (NotFound, D::InvalidRange), (InvalidText, D::InvalidRange), (UnsupportedContent, D::Unsupported),
                (UpdateFailed, D::EngineFailure), (RecoveryFailed, D::EngineFailure),
            ] { assert_eq!(body_field_error(error), expected); }
        }
        {
            use rhwp_wrap::BodyBookmarkError::*;
            for (error, expected) in [
                (NotFound, D::InvalidRange), (InvalidName, D::InvalidRange), (InvalidPosition, D::InvalidRange),
                (DuplicateName, D::Unsupported), (UnsupportedContent, D::Unsupported),
                (UpdateFailed, D::EngineFailure), (RecoveryFailed, D::EngineFailure),
            ] { assert_eq!(bookmark_error(error), expected); }
        }
        {
            use rhwp_wrap::BodyMemoError::*;
            for (error, expected) in [
                (NotFound, D::InvalidRange), (InvalidText, D::InvalidRange), (UnsupportedContent, D::Unsupported),
                (UpdateFailed, D::EngineFailure), (RecoveryFailed, D::EngineFailure),
            ] { assert_eq!(memo_error(error), expected); }
        }
        {
            use rhwp_wrap::HeaderFooterError::*;
            for (error, expected) in [
                (PageNotFound, D::InvalidPageRange), (SectionNotFound, D::InvalidRange), (StoryNotFound, D::InvalidRange),
                (InvalidRange, D::InvalidRange), (AlreadyDeclared, D::HeaderFooterAlreadyDeclared),
                (AmbiguousDeclaration, D::Unsupported), (UnsupportedContent, D::Unsupported),
                (UpdateFailed, D::EngineFailure), (RecoveryFailed, D::EngineFailure),
            ] { assert_eq!(footer_error(error), expected); }
        }
        {
            use rhwp_wrap::CellGeometryError::*;
            for (error, expected) in [
                (ParagraphNotFound, D::InvalidRange), (InvalidPosition, D::InvalidRange), (InvalidPoint, D::InvalidPoint),
                (PageOutOfRange, D::InvalidPageRange), (UnsupportedContent, D::Unsupported),
                (GeometryUnavailable, D::EngineFailure),
            ] { assert_eq!(cell_geometry_error(error), expected); }
        }
        for (error, expected) in [
            (rhwp_wrap::TableDateFillError::InvalidRange, D::InvalidRange),
            (rhwp_wrap::TableDateFillError::InvalidDate, D::InvalidTableDate),
            (rhwp_wrap::TableDateFillError::Edit(EditDocumentError::EditFailed), D::EngineFailure),
            (rhwp_wrap::TableDateFillError::Edit(EditDocumentError::UnsupportedContent), D::Unsupported),
        ] { assert_eq!(table_date_error(error), expected); }
        for (error, expected) in [
            (rhwp_wrap::TableCalculationError::InvalidTarget, D::InvalidRange),
            (rhwp_wrap::TableCalculationError::InvalidFormula, D::InvalidTableFormula),
            (rhwp_wrap::TableCalculationError::Edit(EditDocumentError::RecoveryFailed), D::EngineFailure),
            (rhwp_wrap::TableCalculationError::Edit(EditDocumentError::ParagraphNotFound), D::InvalidRange),
        ] { assert_eq!(table_calculation_error(error), expected); }
        {
            use rhwp_wrap::CharacterFormatQueryError::*;
            for (error, expected) in [
                (ParagraphNotFound, D::InvalidRange), (InvalidPosition, D::InvalidRange), (UnsupportedContent, D::Unsupported),
            ] { assert_eq!(character_query_error(error), expected); }
        }
        {
            use rhwp_wrap::PageSetupError::*;
            for (error, expected) in [
                (SectionNotFound, D::InvalidRange), (InvalidGeometry, D::InvalidPageGeometry), (UnsupportedContent, D::Unsupported),
                (UpdateFailed, D::EngineFailure), (RecoveryFailed, D::EngineFailure),
            ] { assert_eq!(page_setup_error(error), expected); }
        }
        {
            use rhwp_wrap::TableStructureError::*;
            for (error, expected) in [
                (TableNotFound, D::InvalidRange), (InvalidRowIndex, D::InvalidRange), (UnsupportedContent, D::Unsupported),
                (UpdateFailed, D::EngineFailure), (RecoveryFailed, D::EngineFailure),
            ] { assert_eq!(table_structure_error(error), expected); }
        }
        for (error, expected) in [
            (rhwp_wrap::PdfExportError::InvalidPageRange, D::InvalidPageRange),
            (rhwp_wrap::PdfExportError::RenderFailed, D::EngineFailure),
        ] { assert_eq!(pdf_export_error(error), expected); }
    }

    /// R04: normal and invalid input through the engine contract, with Jueony errors only.
    #[test]
    fn the_engine_contract_opens_its_own_bytes_and_translates_invalid_input() {
        let engine = RhwpWrap;
        let document = engine.create().unwrap();
        for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            let bytes = engine.encode(&document, format).unwrap();
            assert!(engine.open(&bytes).is_ok(), "{format:?}");
        }
        assert_eq!(engine.open(&[]).err(), Some(DocumentError::InvalidDocument));
        assert_eq!(engine.open(b"plain text, not a document").err(), Some(DocumentError::Unsupported));
        // A compound-file header with nothing behind it is a corrupt HWP, not an unknown format.
        assert_eq!(engine.open(&[0xD0, 0xCF, 0x11, 0xE0, 0xA1, 0xB1, 0x1A, 0xE1]).err(), Some(DocumentError::InvalidDocument));
        assert_eq!(engine.layout(&document, 5..6).err(), Some(DocumentError::InvalidPageRange));
    }
}
