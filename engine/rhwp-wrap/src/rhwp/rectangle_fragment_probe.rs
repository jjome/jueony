use super::*;
use super::super::rectangle_fragment::{RectangleGeometry, inspect};
use crate::{Document, DocumentFormat, NewDocument, PageRange, TextPosition, new_document, open_document};

const ANCHOR: BodyParagraph = BodyParagraph { section: 0, paragraph: 1 };

fn projection(document: &Document) -> Option<PageBasicRectangle> {
    let layout = document.layout(PageRange(0..1)).ok()?;
    if layout.total_pages != 1 { return None; }
    layout.pages.first()?.basic_rectangle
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
fn g114_hwp_rectangle_removal_requires_exact_saved_preservation() {
    let format = DocumentFormat::Hwp;
    let original = include_bytes!("../../../../apps/editor-native/tests/fixtures/g114-plain-rectangle.hwp");
    let mut source = open_document(original).unwrap();
    let baseline = source.encode(format).unwrap();
    let owner = projection(&source).unwrap().owner;
    let candidate = source.prepare_plain_rectangle_cut(owner).unwrap();
    assert_eq!(source.encode(format).unwrap(), baseline);
    let checkpoint = source.checkpoint().unwrap();
    let mut altered = candidate.clone();
    altered.geometry.fill ^= 1;
    assert!(source.remove_plain_rectangle_for_cut(owner, &altered).is_err());
    assert_eq!(source.encode(format).unwrap(), baseline);
    let caret = source.remove_plain_rectangle_for_cut(owner, &candidate).unwrap();
    assert_eq!(caret, TextPosition { paragraph: owner.anchor, byte: 0 });
    let changed = source.encode(format).unwrap();
    let reopened = open_document(&changed).unwrap();
    assert!(projection(&reopened).is_none());
    assert_eq!(reopened.paragraph_text(BodyParagraph { section: 0, paragraph: 0 }), Ok("원본 앞"));
    assert_eq!(reopened.paragraph_text(BodyParagraph { section: 0, paragraph: 2 }), Ok("원본 뒤"));
    assert!(source.remove_plain_rectangle_for_cut(owner, &candidate).is_err());
    assert_eq!(source.encode(format).unwrap(), changed);
    source.restore_checkpoint(&checkpoint).unwrap();
    assert_eq!(source.encode(format).unwrap(), baseline);
    let mut hwpx = open_document(&source.encode(DocumentFormat::Hwpx).unwrap()).unwrap();
    assert!(hwpx.prepare_plain_rectangle_cut(owner).is_err());
    assert!(hwpx.remove_plain_rectangle_for_cut(owner, &candidate).is_err());
}

#[test]
fn g114_hwp_rectangle_port_verifies_reopen_and_preserves_checkpoints() {
    let hwp = DocumentFormat::Hwp;
    let hwpx = DocumentFormat::Hwpx;
    let at = TextPosition { paragraph: ANCHOR, byte: 0 };
    let style = RectangleGeometry {
        size: (9_000, 6_000), offset: (16_000, 22_000),
        border: (0x0030_2060, 85), fill: 0x00a8_d060,
    };
    let mut source = blank_host(hwp, "원본 앞", "원본 뒤");
    let owner = style.create(&mut source, ANCHOR).unwrap();
    let source = open_document(&source.encode(hwp).unwrap()).unwrap();
    let source_bytes = source.encode(hwp).unwrap();
    let fragment = source.extract_plain_rectangle_fragment(owner).unwrap();
    let wire = fragment.encode_clipboard().unwrap();
    let decoded = crate::PlainRectangleFragment::decode_clipboard(&wire).unwrap();
    assert_eq!(decoded.encode_clipboard().unwrap(), wire);
    let mut version = wire.clone();
    let version_at = b"{\"version\":".len();
    assert_eq!(version[version_at], b'1');
    version[version_at] = b'2';
    assert!(crate::PlainRectangleFragment::decode_clipboard(&version).is_err());
    let mut extra = wire.clone();
    extra.pop();
    extra.extend_from_slice(b",\"extra\":0}");
    assert!(crate::PlainRectangleFragment::decode_clipboard(&extra).is_err());
    let seal_marker = b"\"seal\":[";
    let start = wire.windows(seal_marker.len()).position(|bytes| bytes == seal_marker).unwrap()
        + seal_marker.len();
    let end = start + wire[start..].iter().position(|&byte| byte == b',').unwrap();
    let mut forged_wire = wire.clone();
    let replacement = if &wire[start..end] == b"0" { b'1' } else { b'0' };
    forged_wire.splice(start..end, [replacement]);
    let forged_wire = crate::PlainRectangleFragment::decode_clipboard(&forged_wire).unwrap();
    let mut guarded = open_document(&source_bytes).unwrap();
    guarded.inner.core.set_shape_properties_native(0, ANCHOR.paragraph, 0, r#"{"sizeProtect":true}"#).unwrap();
    assert!(guarded.extract_plain_rectangle_fragment(owner).is_err());
    let mut extra_style = open_document(&source_bytes).unwrap();
    extra_style.inner.core.set_shape_properties_native(0, ANCHOR.paragraph, 0, r#"{"fillPatColor":65280}"#).unwrap();
    assert!(inspect(&extra_style, owner).is_ok());
    assert!(extra_style.extract_plain_rectangle_fragment(owner).is_err());

    let mut target = blank_host(hwp, "대상 앞", "대상 뒤");
    let initial = target.encode(hwp).unwrap();
    let checkpoint = target.checkpoint().unwrap();
    assert!(target.insert_plain_rectangle_fragment(at, &forged_wire).is_err());
    let mut forged = fragment.clone();
    forged.geometry.fill ^= 1;
    assert!(target.insert_plain_rectangle_fragment(at, &forged).is_err());
    let occupied = TextPosition { paragraph: BodyParagraph { paragraph: 2, ..ANCHOR }, byte: 0 };
    for invalid in [TextPosition { byte: 1, ..at }, occupied] {
        assert!(target.insert_plain_rectangle_fragment(invalid, &fragment).is_err());
    }
    assert_eq!(target.encode(hwp).unwrap(), initial);
    let inserted = target.insert_plain_rectangle_fragment(at, &decoded).unwrap();
    let changed = target.encode(hwp).unwrap();
    let reopened = open_document(&changed).unwrap();
    assert_eq!(reopened.extract_plain_rectangle_fragment(inserted), Ok(fragment.clone()));
    assert_eq!(reopened.paragraph_text(occupied.paragraph), Ok("대상 뒤"));
    assert!(target.insert_plain_rectangle_fragment(at, &fragment).is_err());
    assert_eq!(target.encode(hwp).unwrap(), changed);
    target.restore_checkpoint(&checkpoint).unwrap();
    assert_eq!(target.encode(hwp).unwrap(), initial);
    assert_eq!(source.encode(hwp).unwrap(), source_bytes);

    let mut other_format = blank_host(hwpx, "대상 앞", "대상 뒤");
    let initial = other_format.encode(hwpx).unwrap();
    assert!(other_format.insert_plain_rectangle_fragment(at, &fragment).is_err());
    assert_eq!(other_format.encode(hwpx).unwrap(), initial);
    let hwpx_owner = style.create(&mut other_format, ANCHOR).unwrap();
    let other_format = open_document(&other_format.encode(hwpx).unwrap()).unwrap();
    assert!(inspect(&other_format, hwpx_owner).is_ok());
    assert_eq!(other_format.extract_plain_rectangle_fragment(hwpx_owner), Err(EditDocumentError::UnsupportedContent));
    println!("HWP restored and revalidated; altered fragment, occupied host, protected source and HWPX rejected");
}

#[test]
fn g114_plain_rectangle_rebuilds_as_an_editable_shape_in_a_separate_document() {
    let style = RectangleGeometry {
        size: (9_000, 6_000), offset: (16_000, 22_000),
        border: (0x0030_2060, 85), fill: 0x00a8_d060,
    };
    for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
        let mut source = blank_host(format, "원본 앞", "원본 뒤");
        let owner = style.create(&mut source, ANCHOR).unwrap();
        let source = open_document(&source.encode(format).unwrap()).unwrap();
        let original = source.encode(format).unwrap();
        let (fragment, displayed, seal) = inspect(&source, owner).unwrap_or_else(|_| {
            panic!("{format:?}: generated source failed narrow extraction; projection {:?}", projection(&source))
        });
        assert_eq!(fragment, style, "{format:?}");
        assert_eq!(displayed.owner, owner);
        assert_eq!(displayed.fill, Some([0x60, 0xd0, 0xa8]));
        assert_eq!(displayed.stroke.unwrap().0, [0x60, 0x20, 0x30]);
        for patch in [r#"{"sizeProtect":true}"#, r#"{"rotationAngle":10}"#] {
            let mut refused = open_document(&original).unwrap();
            refused.inner.core.set_shape_properties_native(0, ANCHOR.paragraph, 0, patch).unwrap();
            assert!(inspect(&refused, owner).is_err(), "{format:?}: {patch}");
        }
        let mut text_box = blank_host(format, "글상자 앞", "글상자 뒤");
        text_box.inner.core.create_shape_control_native(
            0, ANCHOR.paragraph, 0, style.size.0, style.size.1,
            style.offset.0, style.offset.1, false, "Square", "textbox", false, false, &[],
        ).unwrap();
        assert!(inspect(&text_box, owner).is_err());

        let mut target = blank_host(format, "별도 앞", "별도 뒤");
        let original_target = target.encode(format).unwrap();
        let checkpoint = target.checkpoint().unwrap();
        let inserted = fragment.create(&mut target, ANCHOR).unwrap();
        let mut reopened = open_document(&target.encode(format).unwrap()).unwrap();
        let (restored, actual, actual_seal) = inspect(&reopened, inserted).expect("reopened editable rectangle");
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
