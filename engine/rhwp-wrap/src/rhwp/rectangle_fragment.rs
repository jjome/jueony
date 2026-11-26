use ::rhwp::model::{
    control::Control,
    raw_provenance::{record_digest, section_model_digest},
    shape::{HorzAlign, HorzRelTo, ShapeObject, TextWrap, VertAlign, VertRelTo},
    style::FillType,
};

use super::preservation::{copy_section_model, document_resource_state, raw_section_can_rebuild};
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

impl Document {
    /// Captures a plain, independently visible rectangle in an opened HWP.
    pub fn extract_plain_rectangle_fragment(&self, owner: BodyObjectAddress)
        -> Result<PlainRectangleFragment, EditDocumentError>
    {
        if self.inner.opened_format != Some(DocumentFormat::Hwp) {
            return Err(UNSUPPORTED);
        }
        let (geometry, displayed, seal) = inspect(self, owner)?;
        let fragment = PlainRectangleFragment { geometry, displayed, seal };
        let mut standard = new_document(NewDocument::default()).map_err(|_| UNSUPPORTED)?;
        standard.inner.core.split_paragraph_native(0, 0, 0, None).map_err(|_| UNSUPPORTED)?;
        let canonical = BodyParagraph { section: 0, paragraph: 1 };
        let recreated = fragment.geometry.create(&mut standard, canonical)?;
        verify_reconstruction(&standard, recreated, &fragment)?;
        Ok(fragment)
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
}
