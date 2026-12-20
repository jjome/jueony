//! 떠 있는 본문 PNG의 이동·순서·글 앞뒤 배치 (N021 3차).
//!
//! 한글의 개체 화살표 이동, Shift+PageUp/PageDown(앞으로·뒤으로), Shift+Home/End(맨 앞·맨 뒤),
//! 글 앞으로·글 뒤로에 해당한다. 위치와 배치는 엔진의 `set_picture_properties_native`로,
//! 순서는 엔진 패치 `…-nr16-zord.patch`의 `change_object_z_order_native`로 바꾼다.
//! 어느 쪽이든 예상 구역 모델과 다이제스트로 비교하고 맞지 않으면 원자적으로 되돌린다.

use ::rhwp::model::{control::Control, document::Section, image::Picture, shape::{ShapeComponentAttr, TextWrap}};

use super::{
    body_picture, copy_section_model, document_resource_state, other_section_state, raw_section_can_rebuild,
    section_model_digest, EngineDocument,
};
use crate::{BodyParagraph, EditDocumentError, FloatingPicturePlacement, ObjectOrder, PictureAddress, PictureError};

/// 엔진이 개체 속성에서 다시 채우는 HWP 공통 속성 비트(엔진 `COMMON_OBJ_ATTR_KNOWN_MASK`).
const KNOWN_ATTR_BITS: u32 = 0x01 | (0x03 << 3) | (0x07 << 5) | (0x03 << 8) | (0x07 << 10) | (1 << 13)
    | (1 << 14) | (0x07 << 15) | (0x03 << 18) | (1 << 20) | (0x07 << 21) | (0x03 << 24) | (1 << 26) | (1 << 28);

impl EngineDocument {
    pub(crate) fn floating_png_placement(&self, address: PictureAddress) -> Result<FloatingPicturePlacement, PictureError> {
        if self.body_png_picture(address)?.inline {
            return Err(PictureError::UnsupportedContent);
        }
        let common = &body_picture(&self.core, address)?.common;
        Ok(FloatingPicturePlacement {
            horizontal_offset: common.horizontal_offset as i32,
            vertical_offset: common.vertical_offset as i32,
            z_order: common.z_order,
            over_text: match common.text_wrap {
                TextWrap::InFrontOfText => Some(true),
                TextWrap::BehindText => Some(false),
                _ => None,
            },
        })
    }

    /// 떠 있는 PNG를 기준 위치에서 (`dx`, `dy`) HWPUNIT만큼 옮긴다. 용지의 긴 변을
    /// 넘어가는 위치는 거절한다.
    pub(crate) fn move_floating_png(&mut self, address: PictureAddress, dx: i32, dy: i32) -> Result<bool, PictureError> {
        let placement = self.floating_png_placement(address)?;
        if (dx, dy) == (0, 0) {
            return Ok(false);
        }
        let setup = self.section_page_setup(address.anchor.section).map_err(|_| PictureError::UnsupportedContent)?;
        let (width, height) = setup.oriented_size();
        let limit = i32::try_from(width.0.max(height.0)).map_err(|_| PictureError::UnsupportedContent)?;
        let moved = |offset: i32, delta: i32| {
            offset.checked_add(delta).filter(|value| value.unsigned_abs() <= limit.unsigned_abs())
        };
        // 세로쓰기 구역에서는 세로 위치가 오른쪽에서 왼쪽으로, 가로 위치가 아래로 간다(한글 2024, 12-21).
        let turned = self.core.document().sections[address.anchor.section].section_def.page_def.writing != 0;
        let (across, down) = if turned { (dy, dx.checked_neg().ok_or(PictureError::InvalidPosition)?) } else { (dx, dy) };
        let horizontal = moved(placement.horizontal_offset, across).ok_or(PictureError::InvalidPosition)?;
        let vertical = moved(placement.vertical_offset, down).ok_or(PictureError::InvalidPosition)?;
        let props = format!(r#"{{"horzOffset":{horizontal},"vertOffset":{vertical}}}"#);
        self.edit_floating_png(address, &props, |picture| {
            picture.common.horizontal_offset = horizontal as u32;
            picture.common.vertical_offset = vertical as u32;
            // 위치는 엔진의 변환 지문에 들어 있어, 바뀌면 엔진이 렌더링 행렬을 새로 세운다.
            reset_render_matrix(&mut picture.shape_attr);
        })
    }

    /// 글 앞으로(`true`)·글 뒤로(`false`). 이미 그 배치면 바꾸지 않는다.
    pub(crate) fn set_floating_png_over_text(&mut self, address: PictureAddress, over: bool) -> Result<bool, PictureError> {
        if self.floating_png_placement(address)?.over_text == Some(over) {
            return Ok(false);
        }
        let (name, wrap) = if over { ("InFrontOfText", TextWrap::InFrontOfText) } else { ("BehindText", TextWrap::BehindText) };
        self.edit_floating_png(address, &format!(r#"{{"textWrap":"{name}"}}"#), |picture| picture.common.text_wrap = wrap)
    }

    /// 같은 구역의 도형·그림 사이에서 떠 있는 PNG의 순서를 바꾼다. 이미 끝이면 바꾸지 않는다.
    pub(crate) fn reorder_floating_png(&mut self, address: PictureAddress, order: ObjectOrder) -> Result<bool, PictureError> {
        self.floating_png_placement(address)?;
        let BodyParagraph { section, paragraph } = address.anchor;
        let document = self.core.document();
        let source = &document.sections[section];
        let mut expected = copy_section_model(source);
        if !raw_section_can_rebuild(source, &expected) {
            return Err(PictureError::UnsupportedContent);
        }
        if !plan_object_order(&mut expected, address, order)? {
            return Ok(false);
        }
        let neighbors = other_section_state(document, section);
        let resources = document_resource_state(document);
        let operation = match order {
            ObjectOrder::Forward => "forward",
            ObjectOrder::Backward => "backward",
            ObjectOrder::Front => "front",
            ObjectOrder::Back => "back",
        };
        self.atomic_edit(|core| {
            let failed = EditDocumentError::EditFailed;
            let reply = core.change_object_z_order_native(section, paragraph, address.control, operation).map_err(|_| failed)?;
            if !reply.contains("\"changed\":true") {
                return Err(failed);
            }
            let document = core.document();
            let actual = &document.sections[section];
            if expected.paragraphs.len() != actual.paragraphs.len() {
                return Err(failed);
            }
            for (before, after) in expected.paragraphs.iter_mut().zip(&actual.paragraphs) {
                before.line_segs.clone_from(&after.line_segs);
                before.layout_only_fill_lines = after.layout_only_fill_lines;
                before.hwpx_axis_shift = after.hwpx_axis_shift;
            }
            if section_model_digest(&expected) != section_model_digest(actual)
                || resources != document_resource_state(document)
                || neighbors != other_section_state(document, section)
            {
                return Err(failed);
            }
            Ok(true)
        }).map_err(picture_edit_error)
    }

    /// 엔진 그림 속성 설정 한 번을 예상 모델과 비교해 적용한다.
    fn edit_floating_png(
        &mut self, address: PictureAddress, props: &str, expect: impl FnOnce(&mut Picture),
    ) -> Result<bool, PictureError> {
        let picture = body_picture(&self.core, address)?;
        if picture.common.locked {
            return Err(PictureError::UnsupportedContent);
        }
        let BodyParagraph { section, paragraph } = address.anchor;
        let document = self.core.document();
        let source = &document.sections[section];
        let mut expected = copy_section_model(source);
        if !raw_section_can_rebuild(source, &expected) {
            return Err(PictureError::UnsupportedContent);
        }
        let Some(Control::Picture(planned)) = expected.paragraphs[paragraph].controls.get_mut(address.control) else {
            return Err(PictureError::PictureNotFound);
        };
        expect(&mut **planned);
        let neighbors = other_section_state(document, section);
        let resources = document_resource_state(document);
        self.atomic_edit(|core| {
            let failed = EditDocumentError::EditFailed;
            core.set_picture_properties_native(section, paragraph, address.control, props).map_err(|_| failed)?;
            let placed = body_picture(core, address).map_err(|_| failed)?;
            let Control::Picture(planned) = &mut expected.paragraphs[paragraph].controls[address.control] else {
                return Err(failed);
            };
            // 엔진은 바뀐 필드에서 알려진 속성 비트를 다시 채운다. 그 밖의 비트는 그대로여야 한다.
            if (planned.common.attr ^ placed.common.attr) & !KNOWN_ATTR_BITS != 0 || placed.common.treat_as_char {
                return Err(failed);
            }
            planned.common.attr = placed.common.attr;
            let document = core.document();
            let actual = &document.sections[section];
            if expected.paragraphs.len() != actual.paragraphs.len() {
                return Err(failed);
            }
            for (before, after) in expected.paragraphs.iter_mut().zip(&actual.paragraphs) {
                // 그림 둘레로 되감긴 본문 줄은 새 위치·배치로 다시 접힌다.
                before.line_segs.clone_from(&after.line_segs);
                before.layout_only_fill_lines = after.layout_only_fill_lines;
                before.hwpx_axis_shift = after.hwpx_axis_shift;
            }
            if section_model_digest(&expected) != section_model_digest(actual)
                || resources != document_resource_state(document)
                || neighbors != other_section_state(document, section)
            {
                return Err(failed);
            }
            Ok(true)
        }).map_err(picture_edit_error)
    }
}

/// 엔진 `apply_picture_props_inner`가 변환(크기·위치·회전·대칭)이 바뀐 뒤 하는 일과 같다.
/// 원본 렌더링 바이트를 버리고 행렬을 개체 요소 위치의 평행 이동으로 되돌린다.
fn reset_render_matrix(attr: &mut ShapeComponentAttr) {
    attr.raw_rendering.clear();
    attr.render_tx = f64::from(attr.offset_x);
    attr.render_ty = f64::from(attr.offset_y);
    attr.render_sx = 1.0;
    attr.render_sy = 1.0;
    attr.render_b = 0.0;
    attr.render_c = 0.0;
}

fn picture_edit_error(error: EditDocumentError) -> PictureError {
    match error {
        EditDocumentError::RecoveryFailed => PictureError::RecoveryFailed,
        _ => PictureError::UpdateFailed,
    }
}

/// 엔진 `change_object_z_order_native`와 같은 규칙으로 예상 모델의 순서를 바꾼다.
/// 바꿀 것이 없으면 `false`.
fn plan_object_order(section: &mut Section, address: PictureAddress, order: ObjectOrder) -> Result<bool, PictureError> {
    let unsupported = PictureError::UnsupportedContent;
    let mut objects: Vec<(i32, usize, usize)> = Vec::new();
    for (pi, paragraph) in section.paragraphs.iter().enumerate() {
        for (ci, control) in paragraph.controls.iter().enumerate() {
            let z_order = match control {
                Control::Shape(shape) => shape.z_order(),
                Control::Picture(picture) => picture.common.z_order,
                _ => continue,
            };
            objects.push((z_order, pi, ci));
        }
    }
    objects.sort();
    let target = objects.iter()
        .position(|&(_, pi, ci)| pi == address.anchor.paragraph && ci == address.control)
        .ok_or(PictureError::PictureNotFound)?;
    let current = objects[target].0;
    let last = objects.len() - 1;
    let change = match order {
        ObjectOrder::Front if target < last => Some((objects[last].0.checked_add(1).ok_or(unsupported)?, None)),
        ObjectOrder::Back if target > 0 => Some((objects[0].0.checked_sub(1).ok_or(unsupported)?, None)),
        ObjectOrder::Forward if target < last => {
            let neighbor = objects[target + 1];
            if neighbor.0 == current {
                Some((current.checked_add(1).ok_or(unsupported)?, None))
            } else {
                Some((neighbor.0, Some((neighbor.1, neighbor.2, current))))
            }
        }
        ObjectOrder::Backward if target > 0 => {
            let neighbor = objects[target - 1];
            if neighbor.0 == current {
                Some((current.checked_sub(1).ok_or(unsupported)?, None))
            } else {
                Some((neighbor.0, Some((neighbor.1, neighbor.2, current))))
            }
        }
        _ => None,
    };
    let Some((z_order, neighbor)) = change else { return Ok(false) };
    let mut assign = |paragraph: usize, control: usize, z_order: i32| match &mut section.paragraphs[paragraph].controls[control] {
        Control::Shape(shape) => shape.common_mut().z_order = z_order,
        Control::Picture(picture) => picture.common.z_order = z_order,
        _ => {}
    };
    assign(address.anchor.paragraph, address.control, z_order);
    if let Some((paragraph, control, z_order)) = neighbor {
        assign(paragraph, control, z_order);
    }
    Ok(true)
}

#[cfg(test)]
mod tests {
    use crate::{
        BodyParagraph, DocumentFormat, FloatingPicturePlacement, NewDocument, ObjectOrder, PictureAddress, PictureError,
        new_document, open_document,
    };

    const ANCHOR: BodyParagraph = BodyParagraph { section: 0, paragraph: 0 };
    const FORMATS: [DocumentFormat; 2] = [DocumentFormat::Hwp, DocumentFormat::Hwpx];

    fn png() -> Vec<u8> {
        let mut png = Vec::new();
        let mut writer = png::Encoder::new(&mut png, 1, 1).write_header().unwrap();
        writer.write_image_data(&[42]).unwrap();
        writer.finish().unwrap();
        png
    }

    /// 본문 한 문단에 PNG를 `count`개 넣는다. `floating`이면 모두 띄워 어울림으로 두고,
    /// 아니면 모두 글자처럼 취급한다. 엔진은 본문 그림을 떠 있는 개체로 넣으므로(한글 기본값)
    /// 인라인 그림도 속성을 따로 정해야 한다.
    fn source(count: usize, floating: bool) -> crate::Document {
        let png = png();
        let mut source = new_document(NewDocument::default()).unwrap();
        let core = &mut source.inner.core;
        core.insert_text_native(0, 0, 0, "앞🙂뒤 본문").unwrap();
        for offset in (0..count).rev() {
            core.insert_picture_native(0, 0, offset, &[], &png, 3_000, 1_500, 1, 1, "png", "", None, None).unwrap();
        }
        let pictures = source.pictures_in_paragraph(ANCHOR).unwrap();
        for (index, address) in pictures.iter().enumerate() {
            let props = if floating {
                format!(
                    r#"{{"treatAsChar":false,"horzOffset":{},"vertOffset":900,"textWrap":"Square"}}"#,
                    1_500 + index * 2_000,
                )
            } else {
                r#"{"treatAsChar":true}"#.to_owned()
            };
            source.inner.core.set_picture_properties_native(0, 0, address.control, &props).unwrap();
        }
        source
    }

    /// 렌더링 순서((z_order, 컨트롤) 오름차순)로 아래·위 그림을 고른다.
    fn stacked(document: &crate::Document, pictures: &[PictureAddress]) -> (PictureAddress, PictureAddress) {
        let key = |address: PictureAddress| (document.floating_png_placement(address).unwrap().z_order, address.control);
        if key(pictures[0]) < key(pictures[1]) { (pictures[0], pictures[1]) } else { (pictures[1], pictures[0]) }
    }

    #[test]
    fn print_pdf_leaves_out_pictures_when_asked() {
        let source = source(1, false);
        let has_image = |pdf: &[u8]| pdf.windows(13).any(|window| window == b"/Subtype /Ima") || pdf.windows(12).any(|window| window == b"/Subtype/Ima");
        let all = source.export_print_pdf(crate::PageRange(0..1), 0).unwrap();
        assert!(has_image(&all), "the picture is printed by default");
        let shapes_only = source.export_print_pdf(crate::PageRange(0..1), 1).unwrap();
        assert!(has_image(&shapes_only), "leaving out drawings keeps pictures");
        let without = source.export_print_pdf(crate::PageRange(0..1), 2).unwrap();
        assert!(!has_image(&without), "그림 개체 off leaves the picture out");
        assert_eq!(source.export_print_pdf(crate::PageRange(0..1), 16), Err(crate::PdfExportError::InvalidPageRange));
        // The cached page is untouched: a plain export still has the picture.
        assert!(has_image(&source.export_pdf(crate::PageRange(0..1)).unwrap()));
    }

    /// 개체 설명문: a picture's description is read back; one without, or no object, gives none.
    #[test]
    fn a_picture_gives_its_description() {
        let mut source = source(1, false);
        let picture = source.pictures_in_paragraph(ANCHOR).unwrap()[0];
        let address = crate::BodyObjectAddress { anchor: picture.anchor, control: picture.control };
        assert_eq!(source.body_object_description(address), None, "the fixture has none");
        let model = source.inner.core.document_mut();
        let paragraph = &mut model.sections[ANCHOR.section].paragraphs[ANCHOR.paragraph];
        let ::rhwp::model::control::Control::Picture(stored) = &mut paragraph.controls[picture.control] else { panic!("a picture") };
        stored.common.description = "  회사 로고  ".into();
        assert_eq!(source.body_object_description(address).as_deref(), Some("회사 로고"));
        assert_eq!(source.body_object_description(crate::BodyObjectAddress { control: picture.control + 50, ..address }), None);
    }

    /// 인쇄's 형광펜 off prints highlighted text as if it had no 형광펜.
    #[test]
    fn print_pdf_leaves_out_highlights_when_asked() {
        let text = |shade: Option<[u8; 3]>| {
            let mut document = crate::new_document(crate::NewDocument::default()).unwrap();
            let paragraph = BodyParagraph { section: 0, paragraph: 0 };
            document.apply(crate::DocumentEdit::ReplaceText { range: crate::TextRange { paragraph, bytes: 0..0 }, replacement: "형광펜 시험" }).unwrap();
            if let Some(shade) = shade {
                document.set_body_shade_color(crate::TextRange { paragraph, bytes: 0.."형광펜".len() }, shade).unwrap();
            }
            document
        };
        let plain = text(None).export_print_pdf(crate::PageRange(0..1), 0).unwrap();
        let marked = text(Some([255, 255, 0]));
        assert_eq!(text(None).export_print_pdf(crate::PageRange(0..1), 0).unwrap(), plain, "print PDFs are repeatable");
        assert_ne!(marked.export_print_pdf(crate::PageRange(0..1), 0).unwrap(), plain, "형광펜 is printed by default");
        assert_eq!(marked.export_print_pdf(crate::PageRange(0..1), 8).unwrap(), plain, "형광펜 off prints no shade");
    }

    #[test]
    fn n021_inline_png_is_not_a_floating_object() {
        let source = source(1, false);
        for format in FORMATS {
            let mut document = open_document(&source.encode(format).unwrap()).unwrap();
            let inline = document.pictures_in_paragraph(ANCHOR).unwrap()[0];
            assert!(document.body_png_picture(inline).unwrap().inline, "{format:?}: the fixture picture is inline");
            let before = document.encode(format).unwrap();
            assert_eq!(document.floating_png_placement(inline), Err(PictureError::UnsupportedContent), "{format:?}");
            assert_eq!(document.move_floating_png(inline, 283, 0), Err(PictureError::UnsupportedContent));
            assert_eq!(document.reorder_floating_png(inline, ObjectOrder::Front), Err(PictureError::UnsupportedContent));
            assert_eq!(document.set_floating_png_over_text(inline, true), Err(PictureError::UnsupportedContent));
            assert_eq!(document.encode(format).unwrap(), before);
        }
    }

    #[test]
    fn n021_floating_png_moves_reorders_and_changes_text_side_in_both_formats() {
        let source = source(2, true);
        for format in FORMATS {
            let mut document = open_document(&source.encode(format).unwrap()).unwrap();
            let pictures = document.pictures_in_paragraph(ANCHOR).unwrap();
            let (lower, upper) = stacked(&document, &pictures);
            let before = document.encode(format).unwrap();
            let checkpoint = document.checkpoint().unwrap();
            let start = document.floating_png_placement(lower).unwrap();
            assert_eq!(start.over_text, None, "{format:?}: square wrap is neither side");

            assert_eq!(document.move_floating_png(lower, 283, -283), Ok(true), "{format:?}");
            assert_eq!(document.move_floating_png(lower, 0, 0), Ok(false));
            assert_eq!(document.move_floating_png(lower, i32::MAX, 0), Err(PictureError::InvalidPosition));
            assert_eq!(document.set_floating_png_over_text(lower, false), Ok(true), "{format:?}");
            assert_eq!(document.set_floating_png_over_text(lower, false), Ok(false));
            assert_eq!(document.reorder_floating_png(upper, ObjectOrder::Front), Ok(false), "{format:?}: already on top");
            assert_eq!(document.reorder_floating_png(lower, ObjectOrder::Back), Ok(false), "{format:?}: already at the back");
            assert_eq!(document.reorder_floating_png(lower, ObjectOrder::Forward), Ok(true), "{format:?}");
            assert_eq!(document.reorder_floating_png(lower, ObjectOrder::Front), Ok(false), "{format:?}: now on top");
            let moved = FloatingPicturePlacement {
                horizontal_offset: start.horizontal_offset + 283,
                vertical_offset: start.vertical_offset - 283,
                over_text: Some(false),
                ..document.floating_png_placement(lower).unwrap()
            };
            let reopened = open_document(&document.encode(format).unwrap()).unwrap();
            for document in [&document, &reopened] {
                assert_eq!(document.floating_png_placement(lower), Ok(moved), "{format:?}");
                assert_eq!(stacked(document, &pictures), (upper, lower), "{format:?}: the moved picture is drawn on top");
                assert_eq!(document.floating_png_placement(upper).unwrap().over_text, None, "{format:?}: the other keeps its wrap");
            }
            assert_eq!(document.reorder_floating_png(lower, ObjectOrder::Backward), Ok(true));
            assert_eq!(stacked(&document, &pictures), (lower, upper), "{format:?}");
            assert_eq!(document.reorder_floating_png(upper, ObjectOrder::Back), Ok(true));
            assert_eq!(stacked(&document, &pictures), (upper, lower), "{format:?}");
            assert_eq!(document.set_floating_png_over_text(upper, true), Ok(true));
            assert_eq!(document.floating_png_placement(upper).unwrap().over_text, Some(true));
            document.restore_checkpoint(&checkpoint).unwrap();
            assert_eq!(document.encode(format).unwrap(), before);
        }
    }
}
