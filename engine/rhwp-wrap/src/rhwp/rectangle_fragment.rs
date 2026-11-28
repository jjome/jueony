use ::rhwp::model::{
    control::Control,
    raw_provenance::{record_digest, section_model_digest},
    shape::{HorzAlign, HorzRelTo, ShapeObject, TextWrap, VertAlign, VertRelTo},
    style::FillType,
};

use super::preservation::{ResourceState, copy_section_model, document_resource_state, raw_section_can_rebuild, resource_state};
use super::{body_paragraph, has_unmapped_annotations, supports_plain_body_edit};
use crate::{
    BodyObjectAddress, BodyParagraph, Document, DocumentFormat, EditDocumentError,
    NewDocument, PageBasicRectangle, PageRange, Rect, TextPosition, new_document, open_document,
};

const UNSUPPORTED: EditDocumentError = EditDocumentError::UnsupportedContent;

/// Verified appearance and stored model of one simple HWP body rectangle.
#[derive(Clone, Debug, PartialEq)]
pub struct PlainRectangleFragment {
    pub(super) geometry: RectangleGeometry,
    displayed: PageBasicRectangle,
    seal: [u8; 32],
}

/// A same-format removal readback. The binding and ZIP checks live in the caller.
pub struct PreparedHwpxRectangleCut {
    owner: BodyObjectAddress,
    fragment: PlainRectangleFragment,
    source_seal: [u8; 32],
    section: [u8; 32],
    resources: ResourceState,
    staged: Document,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum HwpxRectangleCutRejection {
    SourceFormat,
    OriginalPackage,
    ShapeOwner,
    SectionModel,
    HostParagraph,
    SavedCaret,
    RemoveShape,
    Encode,
    SavedModel,
    SavedResources,
    Projection,
    ClipboardHwpxRoundTrip,
    ClipboardHwpxSeal,
    ClipboardHwpRoundTrip,
    ClipboardHwpProjection,
}

impl PreparedHwpxRectangleCut {
    pub fn fragment(&self) -> &PlainRectangleFragment { &self.fragment }

    pub fn encode(&self) -> Result<Vec<u8>, EditDocumentError> {
        self.staged.encode(DocumentFormat::Hwpx).map_err(|_| UNSUPPORTED)
    }
}

#[derive(serde::Deserialize, serde::Serialize)]
#[serde(deny_unknown_fields)]
struct RectangleWire {
    version: u8,
    size: [u32; 2],
    offset: [u32; 2],
    border: (u32, i32),
    fill: u32,
    // IEEE bits preserve the exact projected values without JSON float rounding.
    bounds: [u64; 4],
    stroke: u64,
    seal: [u8; 32],
}

impl PlainRectangleFragment {
    pub const MAX_WIRE_BYTES: usize = 1024;

    pub fn encode_clipboard(&self) -> Result<Vec<u8>, EditDocumentError> {
        let geometry = &self.geometry;
        let Rect { x, y, width, height } = self.displayed.bounds;
        let (_, stroke) = self.displayed.stroke.ok_or(UNSUPPORTED)?;
        let wire = RectangleWire {
            version: 1, size: [geometry.size.0, geometry.size.1],
            offset: [geometry.offset.0, geometry.offset.1], border: geometry.border,
            fill: geometry.fill, bounds: [x, y, width, height].map(f64::to_bits),
            stroke: stroke.to_bits(), seal: self.seal,
        };
        wire.validate()?;
        serde_json::to_vec(&wire).map_err(|_| UNSUPPORTED)
    }

    pub fn decode_clipboard(bytes: &[u8]) -> Result<Self, EditDocumentError> {
        if bytes.len() > Self::MAX_WIRE_BYTES { return Err(UNSUPPORTED); }
        let wire: RectangleWire = serde_json::from_slice(bytes).map_err(|_| UNSUPPORTED)?;
        wire.validate()?;
        if serde_json::to_vec(&wire).map_err(|_| UNSUPPORTED)? != bytes {
            return Err(UNSUPPORTED);
        }
        let [x, y, width, height] = wire.bounds.map(f64::from_bits);
        let rgb = |color: u32| {
            let [r, g, b, _] = color.to_le_bytes();
            [r, g, b]
        };
        Ok(Self {
            geometry: RectangleGeometry {
                size: (wire.size[0], wire.size[1]), offset: (wire.offset[0], wire.offset[1]),
                border: wire.border, fill: wire.fill,
            },
            displayed: PageBasicRectangle {
                // Ownership is local to each open document, never transported.
                owner: BodyObjectAddress { anchor: BodyParagraph { section: 0, paragraph: 0 }, control: 0 },
                bounds: Rect { x, y, width, height },
                fill: Some(rgb(wire.fill)), stroke: Some((rgb(wire.border.0), f64::from_bits(wire.stroke))),
            },
            seal: wire.seal,
        })
    }
}

impl RectangleWire {
    fn validate(&self) -> Result<(), EditDocumentError> {
        let [x, y, width, height] = self.bounds.map(f64::from_bits);
        let stroke = f64::from_bits(self.stroke);
        if self.version != 1 || self.size.iter().any(|length| !(1..=1_000_000).contains(length))
            || self.offset.iter().any(|&length| length > 1_000_000)
            || !(1..=1_000).contains(&self.border.1) || self.border.0 >> 24 != 0 || self.fill >> 24 != 0
            || ![x, y, width, height, stroke].iter().all(|length| (0.0..=100_000.0).contains(length))
            || width == 0.0 || height == 0.0 || stroke == 0.0
        {
            return Err(UNSUPPORTED);
        }
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct RectangleGeometry {
    pub(super) size: (u32, u32),
    pub(super) offset: (u32, u32),
    pub(super) border: (u32, i32),
    pub(super) fill: u32,
}

impl RectangleGeometry {
    pub(super) fn create(&self, document: &mut Document, anchor: BodyParagraph)
        -> Result<BodyObjectAddress, EditDocumentError>
    {
        let core = &mut document.inner.core;
        core.create_shape_control_native(
            anchor.section, anchor.paragraph, 0, self.size.0, self.size.1,
            self.offset.0, self.offset.1, false, "Square", "rectangle", false, false, &[],
        ).map_err(|_| UNSUPPORTED)?;
        core.set_shape_properties_native(
            anchor.section, anchor.paragraph, 0,
            &serde_json::json!({
                "borderColor": self.border.0,
                "borderWidth": self.border.1,
                "fillBgColor": self.fill,
            }).to_string(),
        ).map_err(|_| UNSUPPORTED)?;
        Ok(BodyObjectAddress { anchor, control: 0 })
    }
}

fn ordinary_section(document: &Document, anchor: BodyParagraph)
    -> Result<&::rhwp::model::document::Section, EditDocumentError>
{
    let core = &document.inner.core;
    let [section] = core.document().sections.as_slice() else { return Err(UNSUPPORTED) };
    if core.page_count() != 1 || anchor.section != 0 || anchor.paragraph == 0
        || !section.section_def.master_pages.is_empty()
        || section.paragraphs.iter().enumerate().any(|(index, paragraph)| {
            index != anchor.paragraph && (!supports_plain_body_edit(paragraph)
                || paragraph.controls.iter().any(|control| {
                    index != 0 || !matches!(control, Control::SectionDef(_) | Control::ColumnDef(_))
                }))
        })
    {
        return Err(UNSUPPORTED);
    }
    Ok(section)
}

pub(super) fn inspect(document: &Document, owner: BodyObjectAddress)
    -> Result<(RectangleGeometry, PageBasicRectangle, [u8; 32]), EditDocumentError>
{
    ordinary_section(document, owner.anchor)?;
    let layout = document.layout(PageRange(0..1)).map_err(|_| UNSUPPORTED)?;
    let displayed = layout.pages.first().and_then(|page| page.basic_rectangle)
        .filter(|view| view.owner == owner).ok_or(UNSUPPORTED)?;
    let host = body_paragraph(&document.inner.core, owner.anchor).ok_or(UNSUPPORTED)?;
    if owner.control != 0 || !host.text.is_empty() || has_unmapped_annotations(host)
        || host.ctrl_data_records.iter().any(Option::is_some)
    {
        return Err(UNSUPPORTED);
    }
    let [Control::Shape(shape)] = host.controls.as_slice() else { return Err(UNSUPPORTED) };
    let ShapeObject::Rectangle(rectangle) = shape.as_ref() else { return Err(UNSUPPORTED) };
    let common = &rectangle.common;
    let drawing = &rectangle.drawing;
    let solid = drawing.fill.solid.as_ref().ok_or(UNSUPPORTED)?;
    if common.locked || common.size_protect || common.treat_as_char
        || common.text_wrap != TextWrap::Square || drawing.fill.fill_type != FillType::Solid
        || drawing.fill.alpha != 0 || solid.pattern_type != -1
        || drawing.border_line.attr & 0x3f != 1 || !(1..=1_000).contains(&drawing.border_line.width)
        || drawing.border_line.color >> 24 != 0 || solid.background_color >> 24 != 0
        || common.horz_rel_to != HorzRelTo::Paper || common.vert_rel_to != VertRelTo::Paper
        || common.horz_align != HorzAlign::Left || common.vert_align != VertAlign::Top
        || [common.width, common.height, common.horizontal_offset, common.vertical_offset]
            .iter().any(|&length| length > i32::MAX as u32)
    {
        return Err(UNSUPPORTED);
    }
    Ok((RectangleGeometry {
        size: (common.width, common.height),
        offset: (common.horizontal_offset, common.vertical_offset),
        border: (drawing.border_line.color, drawing.border_line.width),
        fill: solid.background_color,
    }, displayed, record_digest(rectangle)))
}

fn stage(destination: &Document, at: TextPosition, fragment: &PlainRectangleFragment)
    -> Result<(Document, BodyObjectAddress), EditDocumentError>
{
    if destination.inner.opened_format != Some(DocumentFormat::Hwp) || at.byte != 0 {
        return Err(UNSUPPORTED);
    }
    let section = ordinary_section(destination, at.paragraph)?;
    let host = section.paragraphs.get(at.paragraph.paragraph).ok_or(UNSUPPORTED)?;
    if !supports_plain_body_edit(host) || !host.text.is_empty() || !host.controls.is_empty()
        || !host.char_offsets.is_empty() || !host.ctrl_data_records.is_empty()
    {
        return Err(UNSUPPORTED);
    }
    let mut expected = copy_section_model(section);
    if !raw_section_can_rebuild(section, &expected) {
        return Err(UNSUPPORTED);
    }
    let original = destination.inner.core.document();
    let mut staged = new_document(NewDocument::default()).map_err(|_| UNSUPPORTED)?;
    staged.inner.core.set_document(original.clone());
    let owner = fragment.geometry.create(&mut staged, at.paragraph)?;
    let reopened = verify_reconstruction(&staged, owner, fragment)?;
    if document_resource_state(original) != document_resource_state(reopened.inner.core.document()) {
        return Err(UNSUPPORTED);
    }
    let actual = &reopened.inner.core.document().sections[0];
    let actual_host = &actual.paragraphs[at.paragraph.paragraph];
    let host = &mut expected.paragraphs[at.paragraph.paragraph];
    host.controls.clone_from(&actual_host.controls);
    host.ctrl_data_records.clone_from(&actual_host.ctrl_data_records);
    host.char_count = host.char_count.checked_add(8).ok_or(UNSUPPORTED)?;
    host.control_mask |= 0x800;
    host.has_para_text = true;
    for (before, after) in expected.paragraphs.iter_mut().zip(&actual.paragraphs) {
        before.line_segs.clone_from(&after.line_segs);
        before.layout_only_fill_lines = after.layout_only_fill_lines;
        before.hwpx_axis_shift = after.hwpx_axis_shift;
    }
    if section_model_digest(&expected) != section_model_digest(actual) {
        return Err(UNSUPPORTED);
    }
    Ok((staged, owner))
}

fn stage_removal(source: &Document, owner: BodyObjectAddress) -> Result<Document, EditDocumentError> {
    let section = ordinary_section(source, owner.anchor)?;
    let original = source.inner.core.document();
    let mut expected = copy_section_model(section);
    if !raw_section_can_rebuild(section, &expected) {
        return Err(UNSUPPORTED);
    }
    let host = expected.paragraphs.get_mut(owner.anchor.paragraph).ok_or(UNSUPPORTED)?;
    if !host.char_offsets.is_empty() {
        return Err(UNSUPPORTED);
    }
    host.controls.clear();
    host.ctrl_data_records.clear();
    host.char_count = host.char_count.checked_sub(8).ok_or(UNSUPPORTED)?;
    host.control_mask &= !0x800;
    host.has_para_text = false;

    let mut staged = new_document(NewDocument::default()).map_err(|_| UNSUPPORTED)?;
    staged.inner.core.set_document(original.clone());
    staged.inner.core.delete_shape_control_native(owner.anchor.section, owner.anchor.paragraph, owner.control)
        .map_err(|_| UNSUPPORTED)?;
    let host = &mut staged.inner.core.document_mut().sections[owner.anchor.section].paragraphs[owner.anchor.paragraph];
    host.control_mask &= !0x800;
    host.has_para_text = false;
    let reopened = open_document(&staged.encode(DocumentFormat::Hwp).map_err(|_| UNSUPPORTED)?)
        .map_err(|_| UNSUPPORTED)?;
    let actual = ordinary_section(&reopened, owner.anchor)?;
    let actual_host = &actual.paragraphs[owner.anchor.paragraph];
    let predicted_host = &mut expected.paragraphs[owner.anchor.paragraph];
    // HWP regenerates the host's line-segment count. Check just that counter
    // against the parsed layout; compare every other header byte as before.
    let previous_header = &predicted_host.raw_header_extra;
    let saved_header = &actual_host.raw_header_extra;
    let count = u16::try_from(actual_host.line_segs.len()).map_err(|_| UNSUPPORTED)?.to_le_bytes();
    if previous_header.get(..4) != saved_header.get(..4)
        || previous_header.get(6..) != saved_header.get(6..)
        || saved_header.get(4..6) != Some(count.as_slice())
    {
        return Err(UNSUPPORTED);
    }
    predicted_host.raw_header_extra.clone_from(saved_header);
    for (before, after) in expected.paragraphs.iter_mut().zip(&actual.paragraphs) {
        before.line_segs.clone_from(&after.line_segs);
        before.layout_only_fill_lines = after.layout_only_fill_lines;
        before.hwpx_axis_shift = after.hwpx_axis_shift;
    }
    let after = reopened.inner.core.document();
    let mut before = source.layout(PageRange(0..1)).map_err(|_| UNSUPPORTED)?;
    let [page] = before.pages.as_mut_slice() else { return Err(UNSUPPORTED) };
    page.basic_rectangle = None;
    let layout = reopened.layout(PageRange(0..1)).map_err(|_| UNSUPPORTED)?;
    let [saved_page] = layout.pages.as_slice() else { return Err(UNSUPPORTED) };
    for (before, after) in page.text.iter_mut().zip(&saved_page.text) {
        if !same_coordinate(before.bounds.y, after.bounds.y) || !same_coordinate(before.baseline_y, after.baseline_y) {
            return Err(UNSUPPORTED);
        }
        before.bounds.y = after.bounds.y;
        before.baseline_y = after.baseline_y;
    }
    if section_model_digest(&expected) != section_model_digest(actual)
        || document_resource_state(original) != document_resource_state(after)
        || record_digest(&original.doc_properties) != record_digest(&after.doc_properties)
        || before.pages != layout.pages || before.total_pages != layout.total_pages
    {
        return Err(UNSUPPORTED);
    }
    Ok(staged)
}

fn same_coordinate(first: f64, second: f64) -> bool {
    first.is_finite() && second.is_finite()
        && (first - second).abs() <= 4.0 * f64::EPSILON * first.abs().max(second.abs()).max(1.0)
}

fn verify_reconstruction(staged: &Document, owner: BodyObjectAddress, fragment: &PlainRectangleFragment)
    -> Result<Document, EditDocumentError>
{
    let reopened = open_document(&staged.encode(DocumentFormat::Hwp).map_err(|_| UNSUPPORTED)?)
        .map_err(|_| UNSUPPORTED)?;
    let (geometry, displayed, seal) = inspect(&reopened, owner)?;
    if geometry != fragment.geometry || seal != fragment.seal
        || displayed != (PageBasicRectangle { owner, ..fragment.displayed })
    {
        return Err(UNSUPPORTED);
    }
    Ok(reopened)
}

fn capture_fragment(document: &Document, owner: BodyObjectAddress) -> Result<PlainRectangleFragment, EditDocumentError> {
    let (geometry, displayed, seal) = inspect(document, owner)?;
    let fragment = PlainRectangleFragment { geometry, displayed, seal };
    let mut standard = new_document(NewDocument::default()).map_err(|_| UNSUPPORTED)?;
    standard.inner.core.split_paragraph_native(0, 0, 0, None).map_err(|_| UNSUPPORTED)?;
    let canonical = BodyParagraph { section: 0, paragraph: 1 };
    let recreated = fragment.geometry.create(&mut standard, canonical)?;
    verify_reconstruction(&standard, recreated, &fragment)?;
    Ok(fragment)
}

fn capture_hwpx_cut_fragment(
    source: &Document, owner: BodyObjectAddress, mut restored: Document,
) -> Result<(PlainRectangleFragment, [u8; 32]), HwpxRectangleCutRejection> {
    use HwpxRectangleCutRejection as Reject;
    let (geometry, displayed, source_seal) = inspect(source, owner).map_err(|_| Reject::ShapeOwner)?;
    let restored_owner = geometry.create(&mut restored, owner.anchor).map_err(|_| Reject::ClipboardHwpxRoundTrip)?;
    let bytes = restored.encode(DocumentFormat::Hwpx).map_err(|_| Reject::ClipboardHwpxRoundTrip)?;
    let restored = open_document(&bytes).map_err(|_| Reject::ClipboardHwpxRoundTrip)?;
    let (restored_geometry, restored_view, restored_seal) = inspect(&restored, restored_owner)
        .map_err(|_| Reject::ClipboardHwpxRoundTrip)?;
    if restored_owner != owner || restored_geometry != geometry || restored_view != displayed {
        return Err(Reject::ClipboardHwpxRoundTrip);
    }
    if restored_seal != source_seal { return Err(Reject::ClipboardHwpxSeal); }

    let mut hwp = new_document(NewDocument::default()).map_err(|_| Reject::ClipboardHwpRoundTrip)?;
    hwp.inner.core.split_paragraph_native(0, 0, 0, None).map_err(|_| Reject::ClipboardHwpRoundTrip)?;
    let canonical = BodyParagraph { section: 0, paragraph: 1 };
    let hwp_owner = geometry.create(&mut hwp, canonical).map_err(|_| Reject::ClipboardHwpRoundTrip)?;
    let bytes = hwp.encode(DocumentFormat::Hwp).map_err(|_| Reject::ClipboardHwpRoundTrip)?;
    let reopened_hwp = open_document(&bytes).map_err(|_| Reject::ClipboardHwpRoundTrip)?;
    let (hwp_geometry, hwp_view, hwp_seal) = inspect(&reopened_hwp, hwp_owner).map_err(|_| Reject::ClipboardHwpRoundTrip)?;
    if hwp_geometry != geometry || hwp_view != (PageBasicRectangle { owner: hwp_owner, ..displayed }) {
        return Err(Reject::ClipboardHwpProjection);
    }
    let fragment = PlainRectangleFragment { geometry, displayed, seal: hwp_seal };
    verify_reconstruction(&hwp, hwp_owner, &fragment).map_err(|_| Reject::ClipboardHwpRoundTrip)?;
    Ok((fragment, source_seal))
}

impl Document {
    /// Stage deletion from a verified HWPX source with a known saved body caret.
    pub fn prepare_bound_hwpx_rectangle_cut(
        &self, original_zip: &[u8], owner: BodyObjectAddress, saved_caret: [u32; 3],
    ) -> Result<PreparedHwpxRectangleCut, HwpxRectangleCutRejection> {
        use HwpxRectangleCutRejection as Reject;
        if self.inner.opened_format != Some(DocumentFormat::Hwpx)
            || owner.anchor.paragraph != 1 || saved_caret[0] != 0 || saved_caret[1] != 2
        {
            return Err(Reject::SourceFormat);
        }
        let mut source = open_document(original_zip).map_err(|_| Reject::OriginalPackage)?;
        if source.inner.opened_format != Some(DocumentFormat::Hwpx) {
            return Err(Reject::OriginalPackage);
        }
        if inspect(self, owner).map_err(|_| Reject::ShapeOwner)? != inspect(&source, owner).map_err(|_| Reject::ShapeOwner)? {
            return Err(Reject::ShapeOwner);
        }
        let live = self.inner.core.document();
        let opened = source.inner.core.document();
        let section = section_model_digest(ordinary_section(self, owner.anchor).map_err(|_| Reject::SectionModel)?);
        let resources = document_resource_state(live);
        let opened_section = ordinary_section(&source, owner.anchor).map_err(|_| Reject::SectionModel)?;
        let mut expected = copy_section_model(opened_section);
        if opened_section.paragraphs.len() != 3 || section_model_digest(opened_section) != section
            || document_resource_state(opened) != resources || !raw_section_can_rebuild(opened_section, &expected)
        {
            return Err(Reject::SectionModel);
        }
        let host = &mut expected.paragraphs[1];
        if host.char_count != 9 || host.control_mask != 0 || !host.char_offsets.is_empty() || host.line_segs.len() != 1 {
            return Err(Reject::HostParagraph);
        }
        host.controls.clear();
        host.ctrl_data_records.clear();
        host.char_count = 1;
        host.has_para_text = false;
        host.line_segs.clear();
        let mut expected_props = opened.doc_properties.clone();
        if (expected_props.caret_list_id, expected_props.caret_para_id, expected_props.caret_char_pos) != (0, 0, 0) {
            return Err(Reject::SavedCaret);
        }
        (expected_props.caret_list_id, expected_props.caret_para_id, expected_props.caret_char_pos) =
            (saved_caret[0], saved_caret[1], saved_caret[2]);
        source.inner.atomic_edit(|core| {
            core.delete_shape_control_native(owner.anchor.section, owner.anchor.paragraph, owner.control)
                .map(|_| ()).map_err(|_| UNSUPPORTED)
        }).map_err(|_| Reject::RemoveShape)?;
        let bytes = source.encode(DocumentFormat::Hwpx).map_err(|_| Reject::Encode)?;
        let reopened = open_document(&bytes).map_err(|_| Reject::SavedModel)?;
        let actual = reopened.inner.core.document();
        if section_model_digest(&expected) != section_model_digest(ordinary_section(&reopened, owner.anchor).map_err(|_| Reject::SavedModel)?) {
            return Err(Reject::SavedModel);
        }
        if record_digest(&expected_props) != record_digest(&actual.doc_properties) {
            return Err(Reject::SavedCaret);
        }
        if resource_state(live, &live.doc_info, &expected_props) != document_resource_state(actual) {
            return Err(Reject::SavedResources);
        }
        let mut before = self.layout(PageRange(0..1)).map_err(|_| Reject::Projection)?;
        let after = reopened.layout(PageRange(0..1)).map_err(|_| Reject::Projection)?;
        let ([before_page], [after_page]) = (before.pages.as_mut_slice(), after.pages.as_slice()) else {
            return Err(Reject::Projection);
        };
        if before_page.basic_rectangle.take().map(|shape| shape.owner) != Some(owner) {
            return Err(Reject::Projection);
        }
        for (before_run, after_run) in before_page.text.iter_mut().zip(&after_page.text) {
            if !same_coordinate(before_run.bounds.y, after_run.bounds.y) || !same_coordinate(before_run.baseline_y, after_run.baseline_y) {
                return Err(Reject::Projection);
            }
            before_run.bounds.y = after_run.bounds.y;
            before_run.baseline_y = after_run.baseline_y;
        }
        if before != after { return Err(Reject::Projection); }
        let (fragment, source_seal) = capture_hwpx_cut_fragment(self, owner, reopened)?;
        Ok(PreparedHwpxRectangleCut { owner, fragment, source_seal, section, resources, staged: source })
    }

    /// Installs the staged model only if the published fragment and current owner still match.
    pub fn commit_bound_hwpx_rectangle_cut(
        &mut self, cut: PreparedHwpxRectangleCut, published: &PlainRectangleFragment,
    ) -> Result<TextPosition, EditDocumentError> {
        let owner = cut.owner;
        let (geometry, displayed, seal) = inspect(self, owner)?;
        if self.inner.opened_format != Some(DocumentFormat::Hwpx) || published != &cut.fragment
            || geometry != published.geometry || displayed != published.displayed || seal != cut.source_seal
            || section_model_digest(ordinary_section(self, owner.anchor)?) != cut.section
            || document_resource_state(self.inner.core.document()) != cut.resources
        {
            return Err(UNSUPPORTED);
        }
        self.inner.atomic_edit(|core| {
            core.set_document(cut.staged.inner.core.document().clone());
            Ok(TextPosition { paragraph: owner.anchor, byte: 0 })
        })
    }

    /// Captures a plain, independently visible rectangle in an opened HWP.
    pub fn extract_plain_rectangle_fragment(&self, owner: BodyObjectAddress)
        -> Result<PlainRectangleFragment, EditDocumentError>
    {
        if self.inner.opened_format != Some(DocumentFormat::Hwp) {
            return Err(UNSUPPORTED);
        }
        capture_fragment(self, owner)
    }

    /// Rebuilds the fragment at an empty body paragraph in a compatible HWP.
    /// The destination is changed only if the staged HWP matches after reopening.
    pub fn insert_plain_rectangle_fragment(&mut self, at: TextPosition, fragment: &PlainRectangleFragment)
        -> Result<BodyObjectAddress, EditDocumentError>
    {
        let (staged, owner) = stage(self, at, fragment)?;
        self.inner.atomic_edit(|core| {
            core.set_document(staged.inner.core.document().clone());
            Ok(owner)
        })
    }

    /// Stages removal and verifies the same-format saved result before publication.
    pub fn prepare_plain_rectangle_cut(&self, owner: BodyObjectAddress)
        -> Result<PlainRectangleFragment, EditDocumentError>
    {
        let fragment = self.extract_plain_rectangle_fragment(owner)?;
        stage_removal(self, owner)?;
        Ok(fragment)
    }

    /// Commits one verified removal if the current shape still matches the published fragment.
    pub fn remove_plain_rectangle_for_cut(&mut self, owner: BodyObjectAddress, published: &PlainRectangleFragment)
        -> Result<TextPosition, EditDocumentError>
    {
        if self.inner.opened_format != Some(DocumentFormat::Hwp) {
            return Err(UNSUPPORTED);
        }
        let (geometry, displayed, seal) = inspect(self, owner)?;
        if geometry != published.geometry || seal != published.seal
            || displayed != (PageBasicRectangle { owner, ..published.displayed })
        {
            return Err(UNSUPPORTED);
        }
        let staged = stage_removal(self, owner)?;
        self.inner.atomic_edit(|core| {
            core.set_document(staged.inner.core.document().clone());
            Ok(TextPosition { paragraph: owner.anchor, byte: 0 })
        })
    }
}
