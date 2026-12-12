//! 개체 속성 for a body OLE object, as Hangul 2024's three-tab dialog (기본, 여백/캡션, 선) sets
//! it: size, 크기 고정, 글자처럼 취급, 본문과의 배치, 가로/세로 기준과 거리, 쪽 영역 안으로 제한,
//! 서로 겹침 허용, 개체와 조판 부호를 항상 같은 쪽에 놓기, 개체 보호하기, 번호 종류, 개체 설명문,
//! 바깥 여백 and the 선. Every change is checked again after HWP and HWPX saves.

use ::rhwp::model::control::Control;
use ::rhwp::model::paragraph::CharShapeRef;
use ::rhwp::model::shape::{Caption, CaptionDirection, CaptionVertAlign, HorzRelTo, ObjectNumberingType, OleShape, ShapeObject, TextWrap, VertRelTo};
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
    /// 선 색.
    pub line_color: [u8; 3],
    /// 선 굵기 (HWPUNIT).
    pub line_width: i32,
    /// 선 종류, in Hangul 2024's own codes: 0 선 없음, 1 실선, 2 점선, 3 파선, 4 일점 쇄선, 5 이점 쇄선, 6 긴 파선, 7 원형 점선,
    /// 8 이중선, 9 가는선-굵은선, 10 굵은선-가는선, 11 삼중선.
    pub line_kind: u8,
    /// 캡션 위치, as Hangul's nine buttons: 0 캡션 없음, 1 왼쪽 위, 2 위, 3 오른쪽 위, 4 왼쪽 가운데,
    /// 5 오른쪽 가운데, 6 왼쪽 아래, 7 아래, 8 오른쪽 아래.
    pub caption: u8,
    /// 캡션 크기 (a side caption's width, HWPUNIT).
    pub caption_width: u32,
    /// 개체와의 간격 (HWPUNIT).
    pub caption_gap: i16,
    /// 여백 부분까지 너비 확대.
    pub caption_full_width: bool,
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
        line_color: { let color = ole.drawing.border_line.color; [(color & 0xFF) as u8, ((color >> 8) & 0xFF) as u8, ((color >> 16) & 0xFF) as u8] },
        line_width: ole.drawing.border_line.width,
        line_kind: (ole.drawing.border_line.attr & 0x3F) as u8,
        caption: ole.caption.as_ref().map_or(0, caption_position),
        caption_width: ole.caption.as_ref().map_or(0, |caption| caption.width),
        caption_gap: ole.caption.as_ref().map_or(0, |caption| caption.spacing),
        caption_full_width: ole.caption.as_ref().is_some_and(|caption| caption.include_margin),
    }
}

/// Hangul's nine caption buttons as a direction and, for side captions, a vertical alignment.
fn caption_layout(position: u8) -> Option<(CaptionDirection, CaptionVertAlign)> {
    use CaptionDirection::{Bottom, Left, Right, Top};
    use CaptionVertAlign::{Bottom as Low, Center, Top as High};
    Some(match position {
        1 => (Left, High),
        2 => (Top, High),
        3 => (Right, High),
        4 => (Left, Center),
        5 => (Right, Center),
        6 => (Left, Low),
        7 => (Bottom, High),
        8 => (Right, Low),
        _ => return None,
    })
}

fn caption_position(caption: &Caption) -> u8 {
    match (caption.direction, caption.vert_align) {
        (CaptionDirection::Top, _) => 2,
        (CaptionDirection::Bottom, _) => 7,
        (CaptionDirection::Left, CaptionVertAlign::Top) => 1,
        (CaptionDirection::Left, CaptionVertAlign::Center) => 4,
        (CaptionDirection::Left, CaptionVertAlign::Bottom) => 6,
        (CaptionDirection::Right, CaptionVertAlign::Top) => 3,
        (CaptionDirection::Right, CaptionVertAlign::Center) => 5,
        (CaptionDirection::Right, CaptionVertAlign::Bottom) => 8,
    }
}

/// A new caption's one paragraph: "그림 n" in the 캡션 style, n counting the captioned OLE
/// objects before `object` and this one.
fn new_caption_line(core: &DocumentCore, object: BodyObjectAddress) -> Result<::rhwp::model::paragraph::Paragraph, EditDocumentError> {
    let document = core.document();
    let styles = &document.doc_info.styles;
    let style = styles.iter().find(|style| style.style_type == 0 && style.local_name == "캡션")
        .or_else(|| styles.iter().find(|style| style.style_type == 0))
        .ok_or(EditDocumentError::UnsupportedContent)?;
    let place = (object.anchor.section, object.anchor.paragraph, object.control);
    let before = document.sections.iter().enumerate().flat_map(|(section, body)| {
        body.paragraphs.iter().enumerate().flat_map(move |(paragraph, host)| {
            host.controls.iter().enumerate().map(move |(control, item)| ((section, paragraph, control), item))
        })
    }).filter(|(at, item)| *at < place && matches!(item, Control::Shape(shape) if matches!(shape.as_ref(), ShapeObject::Ole(ole) if ole.caption.is_some()))).count();
    let mut line = ::rhwp::model::paragraph::Paragraph::new_empty();
    line.para_shape_id = style.para_shape_id;
    line.char_shapes.push(CharShapeRef { start_pos: 0, char_shape_id: u32::from(style.char_shape_id) });
    line.insert_text_at(0, &format!("그림 {}", before + 1));
    Ok(line)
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
        // Without a caption its size, gap and width choice mean nothing and read back as zero.
        let normalized;
        let frame = if frame.caption == 0 {
            normalized = OleFrame { caption_width: 0, caption_gap: 0, caption_full_width: false, ..frame.clone() };
            &normalized
        } else {
            frame
        };
        if &current == frame {
            return Ok(false);
        }
        let wrap = wrap_of(frame.wrap).ok_or(InvalidRange)?;
        if frame.width == 0 || frame.height == 0 || frame.horz_rel > 3 || frame.vert_rel > 2 || frame.numbering > 3
            || frame.margin.iter().any(|side| *side < 0) || frame.line_width < 0 || frame.line_kind > 11 || frame.caption > 8 || frame.caption_gap < 0
            || i32::try_from(frame.width).is_err() || i32::try_from(frame.height).is_err()
        {
            return Err(InvalidRange);
        }
        // A new caption reads 그림 and its number among captioned OLE objects up to this one, in the
        // document's 캡션 style, as a table's new caption does.
        let new_caption = (frame.caption != 0 && current.caption == 0).then(|| new_caption_line(&self.core, object)).transpose()?;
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
            let [red, green, blue] = frame.line_color;
            ole.drawing.border_line.color = u32::from(red) | (u32::from(green) << 8) | (u32::from(blue) << 16);
            ole.drawing.border_line.width = frame.line_width;
            ole.drawing.border_line.attr = (ole.drawing.border_line.attr & !0x3F) | u32::from(frame.line_kind);
            ole.drawing.shape_attr.current_width = frame.width;
            ole.drawing.shape_attr.current_height = frame.height;
            ole.extent_x = frame.width as i32;
            ole.extent_y = frame.height as i32;
            if frame.caption == 0 {
                ole.caption = None;
            } else {
                let (direction, vert_align) = caption_layout(frame.caption).ok_or(InvalidRange)?;
                let caption = ole.caption.get_or_insert_with(|| Caption { paragraphs: new_caption.clone().into_iter().collect(), ..Default::default() });
                caption.direction = direction;
                caption.vert_align = vert_align;
                caption.width = frame.caption_width;
                caption.max_width = frame.width;
                caption.spacing = frame.caption_gap;
                caption.include_margin = frame.caption_full_width;
            }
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

    pub(super) fn sample_document_with_object() -> (crate::Document, BodyObjectAddress) { document_with_object() }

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
        frame.line_color = [0x12, 0x34, 0x56];
        frame.line_width = 283;
        frame.line_kind = 1;
        frame.caption = 7;
        frame.caption_gap = 850;
        frame.caption_width = 3000;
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




#[cfg(test)]
mod hangul_file_tests {
    /// Hangul 2024 saved this HWP with a red 1 mm solid line on an OLE object (a scratch file
    /// made on the coordinator's machine; the test skips where it is missing).
    #[test]
    fn hanguls_ole_line_and_binary_item_read_from_hwp() {
        let path = "C:/Users/jjome/AppData/Local/Temp/claude/s/365521214871/scratchpad/oleline/hangul-line.hwp";
        let Ok(bytes) = std::fs::read(path) else { return };
        let doc = crate::open_document(&bytes).unwrap();
        let object = doc.body_ole_objects().into_iter().next().expect("the object");
        assert!(!object.storage.is_empty(), "its storage is found: the binary item id read as UINT16");
        let address = crate::BodyObjectAddress { anchor: object.paragraph, control: object.control };
        let frame = doc.ole_object_frame(address).unwrap();
        assert_eq!((frame.line_color, frame.line_width, frame.line_kind), ([0xFF, 0, 0], 283, 1));
    }

    /// Hangul 2024 resaved, as HWPX, one Jueony HWP per line kind 1–11: each reads back as that kind.
    #[test]
    fn hanguls_hwpx_line_names_read_as_the_hwp_kinds() {
        let folder = "C:/Users/jjome/AppData/Local/Temp/claude/s/365521214871/scratchpad/oleline/kinds/";
        for kind in 1..=11_u8 {
            let Ok(bytes) = std::fs::read(format!("{folder}kind{kind:02}.hwpx")) else { return };
            let doc = crate::open_document(&bytes).unwrap();
            let object = doc.body_ole_objects().into_iter().next().expect("the object");
            let frame = doc.ole_object_frame(crate::BodyObjectAddress { anchor: object.paragraph, control: object.control }).unwrap();
            assert_eq!(frame.line_kind, kind, "kind {kind}");
        }
    }
}

#[cfg(test)]
mod hangul_sample {
    /// Writes an HWP whose OLE object has a blue 0.5 mm dashed line, for checking in Hangul.
    /// Runs only when JUEONY_OLE_LINE_SAMPLE names the output file.
    #[test]
    fn write_an_ole_line_sample_for_hangul() {
        let Ok(folder) = std::env::var("JUEONY_OLE_LINE_SAMPLE") else { return };
        for kind in 1..=11_u8 {
            let (mut doc, object) = super::tests::sample_document_with_object();
            let mut frame = doc.ole_object_frame(object).unwrap();
            frame.line_color = [0, 0, 0xFF];
            frame.line_width = 141;
            frame.line_kind = kind;
            assert_eq!(doc.set_ole_object_frame(object, &frame), Ok(true));
            std::fs::write(format!("{folder}/kind{kind:02}.hwp"), doc.encode(crate::DocumentFormat::Hwp).unwrap()).unwrap();
        }
        let (mut doc, object) = super::tests::sample_document_with_object();
        let mut frame = doc.ole_object_frame(object).unwrap();
        frame.caption = 7;
        frame.caption_gap = 850;
        assert_eq!(doc.set_ole_object_frame(object, &frame), Ok(true));
        std::fs::write(format!("{folder}/caption.hwp"), doc.encode(crate::DocumentFormat::Hwp).unwrap()).unwrap();
    }
}

#[cfg(test)]
mod caption_tests {
    #[test]
    fn a_caption_comes_and_goes_through_both_formats() {
        let (mut doc, object) = super::tests::sample_document_with_object();
        let mut frame = doc.ole_object_frame(object).unwrap();
        assert_eq!(frame.caption, 0);
        for position in [7_u8, 1, 5] {
            frame.caption = position;
            frame.caption_gap = 850;
            assert_eq!(doc.set_ole_object_frame(object, &frame), Ok(true), "caption {position}");
            for format in [crate::DocumentFormat::Hwp, crate::DocumentFormat::Hwpx] {
                let reopened = crate::open_document(&doc.encode(format).unwrap()).unwrap();
                assert_eq!(reopened.ole_object_frame(object).map(|frame| frame.caption), Some(position), "{format:?}");
            }
        }
        frame.caption = 0;
        assert_eq!(doc.set_ole_object_frame(object, &frame), Ok(true));
        assert_eq!(doc.ole_object_frame(object).unwrap().caption, 0, "and it goes again");
    }
}
