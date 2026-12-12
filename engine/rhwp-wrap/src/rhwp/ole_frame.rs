//! 개체 속성 for a body OLE object, as Hangul 2024's three-tab dialog (기본, 여백/캡션, 선) sets
//! it: size, 크기 고정, 글자처럼 취급, 본문과의 배치, 가로/세로 기준과 거리, 쪽 영역 안으로 제한,
//! 서로 겹침 허용, 개체와 조판 부호를 항상 같은 쪽에 놓기, 개체 보호하기, 번호 종류, 개체 설명문,
//! 바깥 여백. Every change is checked again after HWP and HWPX saves. The 선 tab is not here:
//! the engine's HWP writer keeps no border line for an OLE object, so a line would be lost.

use ::rhwp::model::control::Control;
use ::rhwp::model::shape::{HorzRelTo, ObjectNumberingType, OleShape, ShapeObject, TextWrap, VertRelTo};
use super::{DocumentCore, EngineDocument};
use crate::{BodyObjectAddress, DocumentFormat, EditDocumentError};

/// What the dialog shows and sets. Lengths are HWPUNIT (1/7200 inch).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OleFrame {
    pub width: u32,
    pub height: u32,
    pub size_protect: bool,
    pub treat_as_char: bool,
    /// 본문과의 배치: 0 어울림, 1 자리 차지, 2 글 앞으로, 3 글 뒤로.
    pub wrap: u8,
    /// 가로 기준: 0 종이, 1 쪽, 2 단, 3 문단.
    pub horz_rel: u8,
    pub horz_offset: i32,
    /// 세로 기준: 0 종이, 1 쪽, 2 문단.
    pub vert_rel: u8,
    pub vert_offset: i32,
    /// 쪽 영역 안으로 제한.
    pub limit_to_page: bool,
    pub allow_overlap: bool,
    /// 개체와 조판 부호를 항상 같은 쪽에 놓기.
    pub keep_with_anchor: bool,
    /// 개체 보호하기.
    pub locked: bool,
    /// 번호 종류: 0 없음, 1 그림, 2 표, 3 수식.
    pub numbering: u8,
    pub description: String,
    /// 바깥 여백: 왼쪽, 오른쪽, 위쪽, 아래쪽.
    pub margin: [i16; 4],
}

fn wrap_code(wrap: TextWrap) -> u8 {
    match wrap {
        TextWrap::TopAndBottom => 1,
        TextWrap::InFrontOfText => 2,
        TextWrap::BehindText => 3,
        _ => 0,
    }
}

fn wrap_of(code: u8) -> Option<TextWrap> {
    Some(match code {
        0 => TextWrap::Square,
        1 => TextWrap::TopAndBottom,
        2 => TextWrap::InFrontOfText,
        3 => TextWrap::BehindText,
        _ => return None,
    })
}

fn frame_of(ole: &OleShape) -> OleFrame {
    let common = &ole.common;
    OleFrame {
        width: common.width,
        height: common.height,
        size_protect: common.size_protect,
        treat_as_char: common.treat_as_char,
        wrap: wrap_code(common.text_wrap),
        horz_rel: match common.horz_rel_to { HorzRelTo::Paper => 0, HorzRelTo::Page => 1, HorzRelTo::Column => 2, HorzRelTo::Para => 3 },
        horz_offset: common.horizontal_offset as i32,
        vert_rel: match common.vert_rel_to { VertRelTo::Paper => 0, VertRelTo::Page => 1, VertRelTo::Para => 2 },
        vert_offset: common.vertical_offset as i32,
        limit_to_page: common.flow_with_text,
        allow_overlap: common.allow_overlap,
        keep_with_anchor: common.prevent_page_break != 0,
        locked: common.locked,
        numbering: match common.numbering_type {
            ObjectNumberingType::None => 0,
            ObjectNumberingType::Picture => 1,
            ObjectNumberingType::Table => 2,
            ObjectNumberingType::Equation => 3,
        },
        description: common.description.clone(),
        margin: [common.margin.left, common.margin.right, common.margin.top, common.margin.bottom],
    }
}

fn find_ole(core: &DocumentCore, object: BodyObjectAddress) -> Option<&OleShape> {
    let paragraph = core.document().sections.get(object.anchor.section)?.paragraphs.get(object.anchor.paragraph)?;
    let Some(Control::Shape(shape)) = paragraph.controls.get(object.control) else { return None };
    let ShapeObject::Ole(ole) = shape.as_ref() else { return None };
    Some(ole)
}

impl EngineDocument {
    /// The 개체 속성 of the body OLE object at `object`.
    pub(crate) fn ole_object_frame(&self, object: BodyObjectAddress) -> Option<OleFrame> {
        find_ole(&self.core, object).map(frame_of)
    }

    /// Sets the 개체 속성 of the body OLE object at `object`. False when nothing changed.
    pub(crate) fn set_ole_object_frame(&mut self, object: BodyObjectAddress, frame: &OleFrame) -> Result<bool, EditDocumentError> {
        use EditDocumentError::{EditFailed, InvalidRange, RecoveryFailed, UnsupportedContent};
        let current = self.ole_object_frame(object).ok_or(InvalidRange)?;
        if &current == frame {
            return Ok(false);
        }
        let wrap = wrap_of(frame.wrap).ok_or(InvalidRange)?;
        if frame.width == 0 || frame.height == 0 || frame.horz_rel > 3 || frame.vert_rel > 2 || frame.numbering > 3
            || frame.margin.iter().any(|side| *side < 0)
            || i32::try_from(frame.width).is_err() || i32::try_from(frame.height).is_err()
        {
            return Err(InvalidRange);
        }
        let checkpoint = self.checkpoint().map_err(|_| EditFailed)?;
        let result = (|| -> Result<(), EditDocumentError> {
            let mut staged = self.core.document().clone();
            let section = staged.sections.get_mut(object.anchor.section).ok_or(InvalidRange)?;
            let paragraph = section.paragraphs.get_mut(object.anchor.paragraph).ok_or(InvalidRange)?;
            let Some(Control::Shape(shape)) = paragraph.controls.get_mut(object.control) else { return Err(InvalidRange) };
            let ShapeObject::Ole(ole) = shape.as_mut() else { return Err(InvalidRange) };
            if ole.chart_id_ref.is_some() {
                return Err(UnsupportedContent);
            }
            let common = &mut ole.common;
            common.width = frame.width;
            common.height = frame.height;
            common.size_protect = frame.size_protect;
            common.treat_as_char = frame.treat_as_char;
            common.text_wrap = wrap;
            common.horz_rel_to = [HorzRelTo::Paper, HorzRelTo::Page, HorzRelTo::Column, HorzRelTo::Para][usize::from(frame.horz_rel)];
            common.horizontal_offset = frame.horz_offset as u32;
            common.vert_rel_to = [VertRelTo::Paper, VertRelTo::Page, VertRelTo::Para][usize::from(frame.vert_rel)];
            common.vertical_offset = frame.vert_offset as u32;
            common.flow_with_text = frame.limit_to_page;
            common.allow_overlap = frame.allow_overlap;
            common.prevent_page_break = i32::from(frame.keep_with_anchor);
            common.locked = frame.locked;
            common.numbering_type = [ObjectNumberingType::None, ObjectNumberingType::Picture, ObjectNumberingType::Table, ObjectNumberingType::Equation][usize::from(frame.numbering)];
            common.description.clone_from(&frame.description);
            common.margin.left = frame.margin[0];
            common.margin.right = frame.margin[1];
            common.margin.top = frame.margin[2];
            common.margin.bottom = frame.margin[3];
            ole.drawing.shape_attr.current_width = frame.width;
            ole.drawing.shape_attr.current_height = frame.height;
            ole.extent_x = frame.width as i32;
            ole.extent_y = frame.height as i32;
            super::ole_edit::refresh_ole_record(ole);
            section.raw_stream = None;
            self.core.set_document(staged);
            let check = |candidate: &EngineDocument| -> Result<(), EditDocumentError> {
                (candidate.ole_object_frame(object).as_ref() == Some(frame)).then_some(()).ok_or(EditFailed)
            };
            check(self)?;
            for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
                let reopened = EngineDocument::open(&self.encode(format).map_err(|_| EditFailed)?).map_err(|_| EditFailed)?;
                check(&reopened)?;
            }
            Ok(())
        })();
        if result.is_err() && self.restore_checkpoint(&checkpoint).is_err() {
            return Err(RecoveryFailed);
        }
        self.discard_checkpoint(&checkpoint).map_err(|_| RecoveryFailed)?;
        result.map(|()| true)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// An HWP file holding some text stands in for an object's compound storage.
    fn document_with_object() -> (crate::Document, BodyObjectAddress) {
        use crate::{BodyParagraph, DocumentEdit, NewDocument, PageLength, TextPosition, TextRange, new_document, open_document};
        let mut inner = new_document(NewDocument::default()).unwrap();
        let start = TextRange { paragraph: BodyParagraph { section: 0, paragraph: 0 }, bytes: 0..0 };
        inner.apply(DocumentEdit::ReplaceText { range: start.clone(), replacement: "개체" }).unwrap();
        let storage = inner.encode(DocumentFormat::Hwp).unwrap();
        let mut doc = new_document(NewDocument::default()).unwrap();
        doc.apply(DocumentEdit::ReplaceText { range: start, replacement: "앞뒤" }).unwrap();
        let mut doc = open_document(&doc.encode(DocumentFormat::Hwp).unwrap()).unwrap();
        let at = TextPosition { paragraph: BodyParagraph { section: 0, paragraph: 0 }, byte: "앞".len() };
        doc.insert_ole_object(at, &storage, PageLength(14173), PageLength(8504)).unwrap();
        let object = doc.body_ole_objects()[0].clone();
        (doc, BodyObjectAddress { anchor: object.paragraph, control: object.control })
    }

    #[test]
    fn every_frame_setting_survives_both_formats() {
        let (mut doc, object) = document_with_object();
        let mut frame = doc.ole_object_frame(object).expect("the object");
        frame.width = 9000;
        frame.height = 4500;
        frame.size_protect = true;
        frame.treat_as_char = false;
        frame.wrap = 1;
        frame.horz_rel = 1;
        frame.horz_offset = 1200;
        frame.vert_rel = 2;
        frame.vert_offset = 600;
        frame.limit_to_page = true;
        frame.allow_overlap = true;
        frame.keep_with_anchor = true;
        frame.locked = true;
        frame.numbering = 1;
        frame.description = "개체 설명".to_owned();
        frame.margin = [100, 200, 300, 400];
        assert_eq!(doc.set_ole_object_frame(object, &frame), Ok(true));
        for format in [crate::DocumentFormat::Hwp, crate::DocumentFormat::Hwpx] {
            let reopened = crate::open_document(&doc.encode(format).unwrap()).unwrap();
            assert_eq!(reopened.ole_object_frame(object).as_ref(), Some(&frame), "{format:?}");
        }
        assert_eq!(doc.set_ole_object_frame(object, &frame), Ok(false), "the same frame again changes nothing");
    }

    #[test]
    fn out_of_range_choices_are_refused_and_change_nothing() {
        let (mut doc, object) = document_with_object();
        let before = doc.ole_object_frame(object).unwrap();
        let bad = OleFrame { wrap: 9, ..before.clone() };
        assert_eq!(doc.set_ole_object_frame(object, &bad), Err(EditDocumentError::InvalidRange));
        assert_eq!(doc.ole_object_frame(object), Some(before));
    }
}

