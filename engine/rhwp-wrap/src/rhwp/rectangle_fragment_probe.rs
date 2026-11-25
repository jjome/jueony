use super::*;
use crate::{Document, DocumentFormat, NewDocument, PageRange, new_document, open_document};

const ANCHOR: BodyParagraph = BodyParagraph { section: 0, paragraph: 1 };

#[derive(Debug, PartialEq)]
struct RectangleFragment {
    size: (u32, u32),
    offset: (u32, u32),
    border: (u32, i32),
    fill: u32,
}

impl RectangleFragment {
    fn insert(&self, document: &mut Document) -> BodyObjectAddress {
        let core = &mut document.inner.core;
        assert!(body_paragraph(core, ANCHOR).is_some_and(|host| host.text.is_empty() && host.controls.is_empty()));
        core.create_shape_control_native(
            ANCHOR.section, ANCHOR.paragraph, 0, self.size.0, self.size.1,
            self.offset.0, self.offset.1, false, "Square", "rectangle", false, false, &[],
        ).unwrap();
        core.set_shape_properties_native(
            ANCHOR.section, ANCHOR.paragraph, 0,
            &serde_json::json!({
                "borderColor": self.border.0,
                "borderWidth": self.border.1,
                "fillBgColor": self.fill,
            }).to_string(),
        ).unwrap();
        BodyObjectAddress { anchor: ANCHOR, control: 0 }
    }
}

fn projection(document: &Document) -> Option<PageBasicRectangle> {
    let layout = document.layout(PageRange(0..1)).ok()?;
    if layout.total_pages != 1 { return None; }
    layout.pages.first()?.basic_rectangle
}

fn extract(document: &Document) -> Option<(RectangleFragment, PageBasicRectangle, [u8; 32])> {
    let displayed = projection(document)?;
    let host = body_paragraph(&document.inner.core, displayed.owner.anchor)?;
    if document.inner.core.document().sections.len() != 1 || displayed.owner.anchor != ANCHOR
        || !host.text.is_empty() || has_unmapped_annotations(host)
        || host.ctrl_data_records.iter().any(Option::is_some)
    {
        return None;
    }
    let [Control::Shape(shape)] = host.controls.as_slice() else { return None };
    let ShapeObject::Rectangle(rectangle) = shape.as_ref() else { return None };
    let common = &rectangle.common;
    let drawing = &rectangle.drawing;
    let solid = drawing.fill.solid.as_ref()?;
    if common.locked || common.size_protect || common.treat_as_char
        || common.text_wrap != TextWrap::Square || drawing.fill.fill_type != FillType::Solid
        || drawing.fill.alpha != 0 || solid.pattern_type != -1
        || drawing.border_line.attr & 0x3f != 1
        || common.horz_rel_to != ::rhwp::model::shape::HorzRelTo::Paper
        || common.vert_rel_to != ::rhwp::model::shape::VertRelTo::Paper
        || common.horz_align != HorzAlign::Left || common.vert_align != VertAlign::Top
    {
        return None;
    }
    Some((RectangleFragment {
        size: (common.width, common.height),
        offset: (common.horizontal_offset, common.vertical_offset),
        border: (drawing.border_line.color, drawing.border_line.width),
        fill: solid.background_color,
    }, displayed, record_digest(rectangle)))
}

fn blank_host(format: DocumentFormat, first: &str, last: &str) -> Document {
    let mut document = new_document(NewDocument::default()).unwrap();
    let core = &mut document.inner.core;
    core.insert_text_native(0, 0, 0, first).unwrap();
    core.split_paragraph_native(0, 0, first.chars().count(), None).unwrap();
    core.split_paragraph_native(0, 1, 0, None).unwrap();
    core.insert_text_native(0, 2, 0, last).unwrap();
    open_document(&document.encode(format).unwrap()).unwrap()
}

#[test]
fn g114_plain_rectangle_rebuilds_as_an_editable_shape_in_a_separate_document() {
    let style = RectangleFragment {
        size: (9_000, 6_000), offset: (16_000, 22_000),
        border: (0x0030_2060, 85), fill: 0x00a8_d060,
    };
    for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
        let mut source = blank_host(format, "원본 앞", "원본 뒤");
        let owner = style.insert(&mut source);
        let source = open_document(&source.encode(format).unwrap()).unwrap();
        let original = source.encode(format).unwrap();
        let (fragment, displayed, seal) = extract(&source).unwrap_or_else(|| {
            panic!("{format:?}: generated source failed narrow extraction; projection {:?}", projection(&source))
        });
        assert_eq!(fragment, style, "{format:?}");
        assert_eq!(displayed.owner, owner);
        assert_eq!(displayed.fill, Some([0x60, 0xd0, 0xa8]));
        assert_eq!(displayed.stroke.unwrap().0, [0x60, 0x20, 0x30]);
        for patch in [r#"{"sizeProtect":true}"#, r#"{"rotationAngle":10}"#] {
            let mut refused = open_document(&original).unwrap();
            refused.inner.core.set_shape_properties_native(0, ANCHOR.paragraph, 0, patch).unwrap();
            assert!(extract(&refused).is_none(), "{format:?}: {patch}");
        }
        let mut text_box = blank_host(format, "글상자 앞", "글상자 뒤");
        text_box.inner.core.create_shape_control_native(
            0, ANCHOR.paragraph, 0, style.size.0, style.size.1,
            style.offset.0, style.offset.1, false, "Square", "textbox", false, false, &[],
        ).unwrap();
        assert!(extract(&text_box).is_none());

        let mut target = blank_host(format, "별도 앞", "별도 뒤");
        let original_target = target.encode(format).unwrap();
        let checkpoint = target.checkpoint().unwrap();
        let inserted = fragment.insert(&mut target);
        let mut reopened = open_document(&target.encode(format).unwrap()).unwrap();
        let (restored, actual, actual_seal) = extract(&reopened).expect("reopened editable rectangle");
        assert_eq!(restored, fragment);
        assert_eq!(actual, displayed, "{format:?}: projected bounds, origin, fill and stroke");
        assert_eq!(actual_seal, seal, "{format:?}: stored typed shape");
        let original_target = open_document(&original_target).unwrap();
        let before = original_target.inner.core.document();
        let after = reopened.inner.core.document();
        let exact_resources = document_resource_state(before) == document_resource_state(after);
        if format == DocumentFormat::Hwp {
            assert!(exact_resources);
        } else {
            assert!(!exact_resources);
            let mut expected_properties = before.doc_properties.clone();
            let actual_properties = &after.doc_properties;
            let original_caret = (expected_properties.caret_list_id, expected_properties.caret_para_id,
                expected_properties.caret_char_pos);
            let actual_caret = (actual_properties.caret_list_id, actual_properties.caret_para_id,
                actual_properties.caret_char_pos);
            (expected_properties.caret_list_id, expected_properties.caret_para_id,
                expected_properties.caret_char_pos) = actual_caret;
            assert_ne!(original_caret, actual_caret);
            assert_eq!(record_digest(&expected_properties), record_digest(actual_properties));
            assert!(super::super::preservation::resource_state(before, &before.doc_info, &expected_properties)
                == document_resource_state(after));
            println!("{format:?}: reopened caret {original_caret:?} -> {actual_caret:?}; all other resources match");
        }
        let mut expected = copy_section_model(&before.sections[0]);
        let actual_section = &after.sections[0];
        for (before, after) in expected.paragraphs.iter_mut().zip(&actual_section.paragraphs) {
            before.line_segs.clone_from(&after.line_segs);
            before.layout_only_fill_lines = after.layout_only_fill_lines;
            before.hwpx_axis_shift = after.hwpx_axis_shift;
        }
        let expected_host = &mut expected.paragraphs[ANCHOR.paragraph];
        let actual_host = &actual_section.paragraphs[ANCHOR.paragraph];
        expected_host.controls.clone_from(&actual_host.controls);
        expected_host.ctrl_data_records.clone_from(&actual_host.ctrl_data_records);
        expected_host.char_count += 8;
        expected_host.control_mask |= 0x800;
        expected_host.has_para_text = true;
        if format == DocumentFormat::Hwpx {
            let expected_value = serde_json::to_value(&*expected_host).unwrap();
            let actual_value = serde_json::to_value(actual_host).unwrap();
            let changed_fields = expected_value.as_object().unwrap().iter()
                .filter(|(name, value)| actual_value.get(*name) != Some(*value))
                .map(|(name, _)| name.as_str())
                .collect::<Vec<_>>();
            println!("{format:?}: host fields beyond the HWP insertion model {changed_fields:?}");
            assert_eq!(changed_fields, ["control_mask"]);
            expected_host.control_mask = actual_host.control_mask;
        }
        assert_eq!(section_model_digest(&expected), section_model_digest(actual_section),
            "{format:?}: section definition and non-host paragraphs");
        assert_eq!(reopened.paragraph_text(ANCHOR), Ok(""));
        assert!(reopened.resize_body_rectangle_axis(
            inserted, (PageLength(9_000), PageLength(6_000)), RectangleResizeAxis::Width, PageLength(10_000),
        ).unwrap());
        let resized = open_document(&reopened.encode(format).unwrap()).unwrap();
        assert_eq!(resized.body_objects(ANCHOR).unwrap()[0].width, PageLength(10_000));
        target.restore_checkpoint(&checkpoint).unwrap();
        assert!(projection(&target).is_none());
        assert_eq!(target.encode(format).unwrap(), original_target.encode(format).unwrap());
        assert_eq!(source.encode(format).unwrap(), original);
        println!("{format:?}: {displayed:?}; shape, section neighbors and source match; resize persisted");
    }
}
