//! 캡션 넣기 (Ctrl+N,C) on a body object: a one-paragraph caption under a table, picture,
//! equation or drawing object in the document's 캡션 style, as Hangul 2024 makes for an object
//! that has none.
use super::*;
use super::preservation::{copy_section_model, raw_section_can_rebuild};
use ::rhwp::model::paragraph::CharShapeRef;
use ::rhwp::model::raw_provenance::record_digest;
use ::rhwp::model::shape::{Caption, CaptionDirection, CommonObjAttr, ObjectNumberingType, ShapeObject};
use ::rhwp::model::control::AutoNumberType;
use crate::{BodyObjectAddress, TableAddress};

/// The object header bit that says a caption follows.
pub(super) const CAPTION_FLAG: u32 = 1 << 29;
/// Hangul 2024's new caption (measured 12-13 on tables and 12-14 on pictures and equations): 30 mm
/// side-caption width and a 3 mm gap, the text as wide as the object.
pub(super) const CAPTION_WIDTH: u32 = 8504;
pub(super) const CAPTION_GAP: i16 = 850;

/// The common attributes and caption of a control 캡션 넣기 works on: a table, a picture, an
/// equation or a drawn shape (line, rectangle and text box, ellipse, arc, polygon, curve).
pub(super) fn caption_slot(control: &Control) -> Option<(&CommonObjAttr, Option<&Caption>)> {
    match control {
        Control::Table(table) => Some((&table.common, table.caption.as_ref())),
        Control::Picture(picture) => Some((&picture.common, picture.caption.as_ref())),
        Control::Equation(equation) => Some((&equation.common, equation.caption.as_ref())),
        Control::Shape(shape) => match shape.as_ref() {
            ShapeObject::Line(s) => Some((&s.common, s.drawing.caption.as_ref())),
            ShapeObject::Rectangle(s) => Some((&s.common, s.drawing.caption.as_ref())),
            ShapeObject::Ellipse(s) => Some((&s.common, s.drawing.caption.as_ref())),
            ShapeObject::Arc(s) => Some((&s.common, s.drawing.caption.as_ref())),
            ShapeObject::Polygon(s) => Some((&s.common, s.drawing.caption.as_ref())),
            ShapeObject::Curve(s) => Some((&s.common, s.drawing.caption.as_ref())),
            ShapeObject::Group(s) => Some((&s.common, s.caption.as_ref())),
            ShapeObject::Picture(s) => Some((&s.common, s.caption.as_ref())),
            ShapeObject::Ole(s) => Some((&s.common, s.caption.as_ref())),
            ShapeObject::Chart(s) => Some((&s.common, s.caption.as_ref())),
        },
        _ => None,
    }
}

pub(super) fn caption_slot_mut(control: &mut Control) -> Option<(&mut CommonObjAttr, &mut Option<Caption>)> {
    match control {
        Control::Table(table) => Some((&mut table.common, &mut table.caption)),
        Control::Picture(picture) => Some((&mut picture.common, &mut picture.caption)),
        Control::Equation(equation) => Some((&mut equation.common, &mut equation.caption)),
        Control::Shape(shape) => match shape.as_mut() {
            ShapeObject::Line(s) => Some((&mut s.common, &mut s.drawing.caption)),
            ShapeObject::Rectangle(s) => Some((&mut s.common, &mut s.drawing.caption)),
            ShapeObject::Ellipse(s) => Some((&mut s.common, &mut s.drawing.caption)),
            ShapeObject::Arc(s) => Some((&mut s.common, &mut s.drawing.caption)),
            ShapeObject::Polygon(s) => Some((&mut s.common, &mut s.drawing.caption)),
            ShapeObject::Curve(s) => Some((&mut s.common, &mut s.drawing.caption)),
            ShapeObject::Group(s) => Some((&mut s.common, &mut s.caption)),
            ShapeObject::Picture(s) => Some((&mut s.common, &mut s.caption)),
            ShapeObject::Ole(s) => Some((&mut s.common, &mut s.caption)),
            ShapeObject::Chart(s) => Some((&mut s.common, &mut s.caption)),
        },
        _ => None,
    }
}

/// An object's 번호 종류: the model's, or for an object the engine made without one, the HWP
/// attribute bits 26-28 it stores (1 그림, 2 표, 3 수식).
pub(super) fn numbering_kind(common: &CommonObjAttr) -> ObjectNumberingType {
    match (common.numbering_type, (common.attr >> 26) & 0x7) {
        (ObjectNumberingType::None, 1) => ObjectNumberingType::Picture,
        (ObjectNumberingType::None, 2) => ObjectNumberingType::Table,
        (ObjectNumberingType::None, 3) => ObjectNumberingType::Equation,
        (kind, _) => kind,
    }
}

/// The number kind a caption counts under: its own 자동 번호 when it has one (as Hangul's
/// captions do), otherwise its object's 번호 종류.
fn caption_kind(common: &CommonObjAttr, caption: &Caption) -> ObjectNumberingType {
    caption.paragraphs.iter().flat_map(|line| &line.controls).find_map(|control| match control {
        Control::AutoNumber(number) => match number.number_type {
            AutoNumberType::Picture => Some(ObjectNumberingType::Picture),
            AutoNumberType::Table => Some(ObjectNumberingType::Table),
            AutoNumberType::Equation => Some(ObjectNumberingType::Equation),
            _ => None,
        },
        _ => None,
    }).unwrap_or_else(|| numbering_kind(common))
}

impl EngineDocument {
    pub(crate) fn create_table_caption(&mut self, owner: TableAddress, text: &str) -> Result<(), EditDocumentError> {
        let address = BodyObjectAddress { anchor: owner.anchor, control: owner.control };
        match body_paragraph(&self.core, owner.anchor).and_then(|host| host.controls.get(owner.control)) {
            Some(Control::Table(_)) => self.create_object_caption(address, text),
            _ => Err(EditDocumentError::InvalidRange),
        }
    }

    /// 캡션 넣기 on the body table, picture, equation or drawn shape at `owner`. An empty `text`
    /// takes Hangul's default, which follows the object's 번호 종류 (measured 12-13 on tables and
    /// 12-14 on pictures and equations): 표, 그림 or 수식 and the number of captions of that
    /// kind up to this one (each kind counts on its own, whatever the objects are), or an empty
    /// caption for an object numbered as none.
    pub(crate) fn create_object_caption(&mut self, owner: BodyObjectAddress, text: &str) -> Result<(), EditDocumentError> {
        use EditDocumentError::{EditFailed, InvalidRange, RecoveryFailed, UnsupportedContent};
        let BodyParagraph { section, paragraph } = owner.anchor;
        let original = self.core.document();
        let source = original.sections.get(section).ok_or(InvalidRange)?;
        let host = source.paragraphs.get(paragraph).ok_or(InvalidRange)?;
        let (common, caption) = host.controls.get(owner.control).and_then(caption_slot).ok_or(InvalidRange)?;
        let numbered;
        let default = text.is_empty();
        let text = if default {
            let place = (section, paragraph, owner.control);
            let kind = numbering_kind(common);
            let before = original.sections.iter().enumerate().flat_map(|(section, body)| {
                body.paragraphs.iter().enumerate().flat_map(move |(paragraph, host)| {
                    host.controls.iter().enumerate().map(move |(control, item)| ((section, paragraph, control), item))
                })
            }).filter(|(at, item)| *at < place && caption_slot(item).is_some_and(|(common, caption)| {
                caption.is_some_and(|caption| caption_kind(common, caption) == kind)
            })).count();
            numbered = match kind {
                ObjectNumberingType::Table => format!("표 {}", before + 1),
                ObjectNumberingType::Picture => format!("그림 {}", before + 1),
                ObjectNumberingType::Equation => format!("수식 {}", before + 1),
                ObjectNumberingType::None => String::new(),
            };
            numbered.as_str()
        } else {
            text
        };
        if (!default && text.is_empty()) || text.trim() != text || text.chars().count() > 160
            || text.chars().any(|ch| ch.is_control() || matches!(ch, '\u{fffc}' | '\u{2028}' | '\u{2029}'))
        {
            return Err(InvalidRange);
        }
        if caption.is_some() || common.locked || common.attr & CAPTION_FLAG != 0 {
            return Err(UnsupportedContent);
        }
        if !raw_section_can_rebuild(source, &copy_section_model(source)) {
            return Err(UnsupportedContent);
        }
        let texts: Vec<String> = source.paragraphs.iter().map(|paragraph| paragraph.text.clone()).collect();
        let mut staged = original.clone();
        let styles = &staged.doc_info.styles;
        let style_index = styles.iter().position(|style| style.style_type == 0 && style.local_name == "캡션")
            .or_else(|| styles.iter().position(|style| style.style_type == 0))
            .ok_or(UnsupportedContent)?;
        let style = &styles[style_index];
        let (para_shape_id, char_shape_id) = (style.para_shape_id, u32::from(style.char_shape_id));
        let style_id = u8::try_from(style_index).map_err(|_| UnsupportedContent)?;
        let target = &mut staged.sections[section];
        let control = target.paragraphs.get_mut(paragraph)
            .and_then(|host| host.controls.get_mut(owner.control)).ok_or(InvalidRange)?;
        // A table's and an equation's HWP header keep the flags in their stored control data
        // too; a table also keeps them in its own record. All must agree before one changes.
        let flags = caption_slot(control).ok_or(InvalidRange)?.0.attr;
        let stored = match control {
            Control::Table(table) => {
                if !table.raw_ctrl_data.is_empty() && (table.attr != flags
                    || table.raw_ctrl_data.get(..4) != Some(flags.to_le_bytes().as_slice()))
                {
                    return Err(UnsupportedContent);
                }
                !table.raw_ctrl_data.is_empty()
            }
            Control::Equation(equation) => {
                if !equation.raw_ctrl_data.is_empty() && equation.raw_ctrl_data.get(..4) != Some(flags.to_le_bytes().as_slice()) {
                    return Err(UnsupportedContent);
                }
                !equation.raw_ctrl_data.is_empty()
            }
            _ => false,
        };
        let mut line = ::rhwp::model::paragraph::Paragraph::new_empty();
        line.para_shape_id = para_shape_id;
        line.style_id = style_id;
        line.char_shapes.push(CharShapeRef { start_pos: 0, char_shape_id });
        line.insert_text_at(0, text);
        {
            let (common, caption) = caption_slot_mut(control).ok_or(InvalidRange)?;
            let width = common.width;
            *caption = Some(Caption {
                direction: CaptionDirection::Bottom, width: CAPTION_WIDTH, max_width: width, spacing: CAPTION_GAP,
                paragraphs: vec![line], ..Default::default()
            });
            common.attr |= CAPTION_FLAG;
        }
        if stored {
            match control {
                Control::Table(table) => {
                    table.attr = table.common.attr;
                    table.raw_ctrl_data[..4].copy_from_slice(&table.common.attr.to_le_bytes());
                    table.raw_ctrl_seal = Some(record_digest(&table.common));
                }
                Control::Equation(equation) => {
                    equation.raw_ctrl_data[..4].copy_from_slice(&equation.common.attr.to_le_bytes());
                    equation.raw_ctrl_seal = Some(record_digest(&equation.common));
                }
                _ => {}
            }
        }
        target.raw_stream = None;
        target.raw_provenance = None;

        // The caption is there with its text, the body text is as it was, and both formats keep
        // both after a save.
        let check = |candidate: &DocumentCore| -> Result<(), EditDocumentError> {
            let control = body_paragraph(candidate, owner.anchor).and_then(|host| host.controls.get(owner.control))
                .ok_or(EditFailed)?;
            let caption = caption_slot(control).and_then(|(_, caption)| caption).ok_or(EditFailed)?;
            let current = candidate.document().sections.get(section).ok_or(EditFailed)?;
            let same_body = current.paragraphs.iter().map(|paragraph| &paragraph.text).eq(texts.iter());
            match caption.paragraphs.as_slice() {
                [line] if line.text == text && caption.direction == CaptionDirection::Bottom && same_body => Ok(()),
                _ => Err(EditFailed),
            }
        };
        let verify = |candidate: &Self| -> Result<(), EditDocumentError> {
            check(&candidate.core)?;
            candidate.layout(PageRange(0..1)).map_err(|_| EditFailed)?;
            for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
                let reopened = Self::open(&candidate.encode(format).map_err(|_| EditFailed)?).map_err(|_| EditFailed)?;
                check(&reopened.core)?;
            }
            Ok(())
        };
        let checkpoint = self.checkpoint().map_err(|_| EditFailed)?;
        self.core.set_document(staged);
        // The caption's lines break at the object's width (at least 1440), and a picture or
        // equation set like a character gets a taller line, as in Hangul, where the object, the
        // gap and the caption stand on the line together (a table's caption is laid out apart).
        let result = self.core.reflow_object_host_native(section, paragraph, owner.control).map_err(|_| EditFailed)
            .and_then(|()| self.refit_split_table_for_caption(owner))
            .and_then(|()| verify(self));
        if result.is_err() && self.restore_checkpoint(&checkpoint).is_err() {
            return Err(RecoveryFailed);
        }
        self.discard_checkpoint(&checkpoint).map_err(|_| RecoveryFailed)?;
        result
    }

    /// A table running over pages keeps the height of its rows on the first page (표 만들기 and
    /// 줄 추가 store it so); with a caption under it Hangul 2024 keeps the caption's room free
    /// there and stores the fewer rows' height (12-17, 평행 단 after 30 lines: 13 rows of a
    /// 20-row table, 11 after 캡션 넣기; after 25 lines 19 and 18). Lays the table out whole
    /// again and fits its height to the rows its first page now holds.
    pub(super) fn refit_split_table_for_caption(&mut self, owner: BodyObjectAddress) -> Result<(), EditDocumentError> {
        use EditDocumentError::EditFailed;
        let BodyParagraph { section, paragraph } = owner.anchor;
        let address = TableAddress { anchor: owner.anchor, control: owner.control };
        let Some(Control::Table(table)) = body_paragraph(&self.core, owner.anchor).and_then(|host| host.controls.get(owner.control)) else {
            return Ok(());
        };
        if table.cells.iter().any(|cell| cell.row_span != 1) {
            return Ok(());
        }
        let full: u32 = (0..table.row_count).map(|row| {
            table.cells.iter().filter(|cell| cell.row == row).map(super::text_to_table::cell_laid_out_height).max().unwrap_or(0)
        }).sum();
        if table.common.height >= full {
            return Ok(());
        }
        let set_height = |core: &mut DocumentCore, height: Option<u32>| -> Result<(), EditDocumentError> {
            let host = core.document_mut().sections.get_mut(section)
                .and_then(|body| body.paragraphs.get_mut(paragraph)).ok_or(EditFailed)?;
            let Some(Control::Table(table)) = host.controls.get_mut(owner.control) else { return Err(EditFailed) };
            if let Some(height) = height {
                table.common.height = height;
                if let Some(bytes) = table.raw_ctrl_data.get_mut(16..20) {
                    bytes.copy_from_slice(&height.to_le_bytes());
                }
            }
            if table.raw_ctrl_seal.is_some() {
                table.raw_ctrl_seal = Some(record_digest(&table.common));
            }
            Ok(())
        };
        set_height(&mut self.core, Some(full))?;
        self.core.reflow_object_host_native(section, paragraph, owner.control).map_err(|_| EditFailed)?;
        super::text_to_table::fit_split_table_height(&mut self.core, address)?;
        set_height(&mut self.core, None)?;
        self.core.reflow_object_host_native(section, paragraph, owner.control).map_err(|_| EditFailed)
    }
}

#[cfg(test)]
mod tests {
    use crate::{new_document, open_document, BodyParagraph, DocumentEdit, DocumentFormat, NewDocument, TableAddress, TextPosition};
    use rhwp::model::control::Control;

    fn table(document: &crate::Document) -> TableAddress {
        let section = &document.inner.core.document().sections[0];
        section.paragraphs.iter().enumerate().find_map(|(paragraph, owner)| {
            owner.controls.iter().position(|control| matches!(control, Control::Table(_)))
                .map(|control| TableAddress { anchor: BodyParagraph { section: 0, paragraph }, control })
        }).expect("a table")
    }

    #[test]
    fn a_caption_goes_under_a_table_and_survives_both_formats() {
        let mut document = new_document(NewDocument::default()).unwrap();
        document.apply(DocumentEdit::InsertTable { at: TextPosition { paragraph: BodyParagraph { section: 0, paragraph: 0 }, byte: 0 }, rows: 2, columns: 2 }).unwrap();
        for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            let mut copy = open_document(&document.encode(format).unwrap()).unwrap();
            let address = table(&copy);
            copy.create_table_caption(address, "").unwrap();
            assert_eq!(copy.create_table_caption(address, "표 2"), Err(crate::EditDocumentError::UnsupportedContent), "{format:?}: one caption");
            let reopened = open_document(&copy.encode(format).unwrap()).unwrap();
            let caption = super::body_table(&reopened.inner.core, table(&reopened)).unwrap().caption.as_ref().unwrap();
            assert_eq!(caption.paragraphs.len(), 1, "{format:?}");
            assert_eq!(caption.paragraphs[0].text, "표 1", "{format:?}");
            assert_eq!(copy.create_table_caption(address, " "), Err(crate::EditDocumentError::InvalidRange));
        }
    }

    /// Hangul 2024 (12-13, COM): seven 1×2 tables made by 표 만들기, the second, fourth and sixth
    /// set to 번호 종류 없음, 그림 and 수식, each given 캡션 넣기 in order
    /// (`hangul-caption-kinds.hwpx`). The captions read 표 1, (empty), 표 2, 그림 1, 표 3, 수식 1,
    /// 표 4: a caption numbers the captioned objects of its table's kind only. Jueony's new
    /// tables are numbered as tables like Hangul's (they were numbered as none), and its default
    /// caption follows the kind the same way, also after HWP and HWPX saves.
    #[test]
    fn default_captions_number_by_the_tables_kind_like_hangul() {
        use rhwp::model::shape::ObjectNumberingType;
        let hangul = open_document(include_bytes!("../../tests/fixtures/hangul-caption-kinds.hwpx")).unwrap();
        let caption_text = |document: &crate::Document| -> Vec<String> {
            document.inner.core.document().sections[0].paragraphs.iter().flat_map(|host| &host.controls).filter_map(|control| match control {
                Control::Table(table) => Some(table.caption.as_ref().map_or_else(|| "none".to_owned(), |caption| {
                    let line = &caption.paragraphs[0];
                    let number = line.controls.iter().find_map(|control| match control {
                        Control::AutoNumber(number) => Some(number.number),
                        _ => None,
                    });
                    number.map_or_else(|| line.text.trim().to_owned(), |number| format!("{} {number}", line.text.trim()))
                })),
                _ => None,
            }).collect()
        };
        let expected = caption_text(&hangul);
        assert_eq!(expected, ["표 1", "", "표 2", "그림 1", "표 3", "수식 1", "표 4"]);
        let kinds: Vec<ObjectNumberingType> = hangul.inner.core.document().sections[0].paragraphs.iter().flat_map(|host| &host.controls)
            .filter_map(|control| match control { Control::Table(table) => Some(table.common.numbering_type), _ => None }).collect();

        let mut document = new_document(NewDocument::default()).unwrap();
        for _ in 0..kinds.len() {
            let last = document.inner.core.document().sections[0].paragraphs.len() - 1;
            let at = TextPosition { paragraph: BodyParagraph { section: 0, paragraph: last }, byte: 0 };
            document.insert_table_with_width(at, 1, 2, crate::PageLength(41_954)).unwrap();
        }
        let tables: Vec<TableAddress> = document.inner.core.document().sections[0].paragraphs.iter().enumerate().flat_map(|(paragraph, host)| {
            host.controls.iter().enumerate().filter(|(_, control)| matches!(control, Control::Table(_)))
                .map(move |(control, _)| TableAddress { anchor: BodyParagraph { section: 0, paragraph }, control })
        }).collect();
        assert_eq!(tables.len(), kinds.len());
        for (&table, kind) in tables.iter().zip(&kinds) {
            assert_eq!(document.table_numbering(table), Ok(2), "a new table is numbered as a table");
            let wanted = match kind { ObjectNumberingType::None => 0, ObjectNumberingType::Picture => 1, ObjectNumberingType::Table => 2, ObjectNumberingType::Equation => 3 };
            document.set_table_numbering(table, wanted).unwrap();
        }
        for &table in &tables {
            document.create_table_caption(table, "").unwrap();
        }
        assert_eq!(caption_text(&document), expected);
        for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            assert_eq!(caption_text(&open_document(&document.encode(format).unwrap()).unwrap()), expected, "{format:?}");
        }
    }
}

#[cfg(test)]
mod object_tests {
    use super::caption_slot;
    use crate::{open_document, BodyObjectAddress, BodyParagraph, DocumentFormat, EditDocumentError};
    use rhwp::model::control::Control;
    use rhwp::parser::record::Record;

    const BEFORE_HWP: &[u8] = include_bytes!("../../tests/fixtures/hangul-object-captions-before.hwp");
    const BEFORE_HWPX: &[u8] = include_bytes!("../../tests/fixtures/hangul-object-captions-before.hwpx");
    const AFTER_HWP: &[u8] = include_bytes!("../../tests/fixtures/hangul-object-captions.hwp");
    const AFTER_HWPX: &[u8] = include_bytes!("../../tests/fixtures/hangul-object-captions.hwpx");

    fn objects(document: &crate::Document) -> Vec<BodyObjectAddress> {
        document.inner.core.document().sections[0].paragraphs.iter().enumerate().flat_map(|(paragraph, host)| {
            host.controls.iter().enumerate().filter(|(_, control)| caption_slot(control).is_some())
                .map(move |(control, _)| BodyObjectAddress { anchor: BodyParagraph { section: 0, paragraph }, control })
        }).collect()
    }

    /// What 캡션 넣기 decides for each object: its kind, size and caption flag, and its caption's
    /// side, side width, gap, margin choice, paragraph and character shapes and text, a Hangul
    /// 자동 번호 read as its number.
    fn captions(document: &crate::Document) -> Vec<String> {
        document.inner.core.document().sections[0].paragraphs.iter().flat_map(|host| &host.controls).filter_map(|control| {
            let (common, caption) = caption_slot(control)?;
            let kind = match control { Control::Table(_) => "표", Control::Picture(_) => "그림", Control::Equation(_) => "수식", _ => "도형" };
            let caption = caption.map_or_else(|| "none".to_owned(), |caption| {
                let lines: Vec<String> = caption.paragraphs.iter().map(|line| {
                    let number = line.controls.iter().find_map(|control| match control {
                        Control::AutoNumber(number) => Some(number.number),
                        _ => None,
                    });
                    let text = number.map_or_else(|| line.text.trim().to_owned(), |number| format!("{} {number}", line.text.trim()));
                    format!("'{text}' para {} style {} char {:?}", line.para_shape_id, line.style_id,
                        line.char_shapes.iter().map(|shape| shape.char_shape_id).collect::<Vec<_>>())
                }).collect();
                format!("{:?} width {} gap {} full {} {lines:?}", caption.direction, caption.width, caption.spacing, caption.include_margin)
            });
            Some(format!("{kind} {}x{} {:?} | {caption}", common.width, common.height, common.numbering_type))
        }).collect()
    }

    /// The caption's HWP records as saved: its list header but the last-width field (Hangul
    /// writes it as laid out, 0xFFFFFFFF before a layout) and its paragraph text.
    fn hwp_caption_headers(bytes: &[u8]) -> Vec<Vec<u8>> {
        let document = open_document(bytes).unwrap();
        let raw = document.inner.core.document().sections[0].raw_stream.clone().expect("a stored section");
        let records = Record::read_all(&raw).unwrap();
        records.iter().filter(|record| record.tag_id == rhwp::parser::tags::HWPTAG_LIST_HEADER && record.data.len() >= 22)
            .filter(|record| u32::from_le_bytes(record.data[8..12].try_into().unwrap()) & 0x3 == 3)
            .map(|record| [&record.data[..18], &record.data[22..]].concat()).collect()
    }

    /// The caption flag (attribute bit 29) of each picture, equation and table header as saved.
    fn hwp_caption_flags(bytes: &[u8]) -> Vec<(Vec<u8>, bool)> {
        let document = open_document(bytes).unwrap();
        let raw = document.inner.core.document().sections[0].raw_stream.clone().expect("a stored section");
        Record::read_all(&raw).unwrap().into_iter()
            .filter(|record| record.tag_id == rhwp::parser::tags::HWPTAG_CTRL_HEADER && record.data.len() >= 8
                && [b" osg", b"deqe", b" lbt"].iter().any(|id| record.data[..4] == id[..]))
            .map(|record| (record.data[..4].to_vec(), u32::from_le_bytes(record.data[4..8].try_into().unwrap()) & (1 << 29) != 0))
            .collect()
    }

    /// For each object: the height and baseline of its paragraph's first line and its caption's
    /// lines (height, spacing, width), as stored.
    fn lines(document: &crate::Document) -> Vec<String> {
        document.inner.core.document().sections[0].paragraphs.iter().flat_map(|host| {
            host.controls.iter().filter_map(move |control| {
                let (_, caption) = caption_slot(control)?;
                let line = host.line_segs.first()?;
                let caption_lines: Vec<(i32, i32, i32)> = caption.map(|caption| caption.paragraphs.iter().flat_map(|line| &line.line_segs)
                    .map(|seg| (seg.line_height, seg.line_spacing, seg.segment_width)).collect()).unwrap_or_default();
                Some(format!("line {} base {} caption {caption_lines:?}", line.line_height, line.baseline_distance))
            })
        }).collect()
    }

    /// Where page 1 puts the pictures and equations and the caption words (그림, 수식, 표), in
    /// whole DIPs.
    fn placed(document: &crate::Document) -> Vec<String> {
        let page = &document.layout(crate::PageRange(0..1)).unwrap().pages[0];
        let at = |bounds: crate::Rect| format!("{:.0},{:.0}", bounds.x, bounds.y);
        let mut placed: Vec<String> = page.pictures.iter().map(|picture| format!("picture {}", at(picture.bounds)))
            .chain(page.equations.iter().map(|equation| format!("equation {}", at(equation.bounds)))).collect();
        placed.extend(page.text.iter().filter(|run| ["그", "수", "식", "표"].iter().any(|word| run.text.trim_start().starts_with(word)))
            .map(|run| format!("{} {}", run.text.trim().chars().next().unwrap_or(' '), at(run.bounds))));
        placed
    }

    fn caption_tags(section: &str) -> Vec<String> {
        section.match_indices("<hp:caption ").map(|(at, _)| {
            let tag = &section[at..at + section[at..].find('>').unwrap()];
            tag[..tag.find(" lastWidth").unwrap_or(tag.len())].to_owned()
        }).collect()
    }

    /// Hangul 2024 (12-14, COM, fixtures `hangul-object-captions-before` and
    /// `hangul-object-captions`): in a new document a 60×40 px picture, the equation a+b, a second
    /// picture, a 1×2 table and the equation x^2, each chosen and given 캡션 넣기
    /// (`ShapeObjAttachCaption`) in order. Each caption goes under its object (side BOTTOM, side
    /// width 8504, gap 850, no margin) in the 캡션 style and reads 그림 1, 수식 1, 그림 2, 표 1,
    /// 수식 2: each kind counts on its own. No object changes size. Jueony's 캡션 넣기 on the same
    /// document before the captions gives the same captions in the model and in the saved HWP
    /// records and HWPX XML (Hangul numbers with a 자동 번호, Jueony with the number as text).
    #[test]
    fn object_captions_match_hanguls_in_both_formats() {
        let hangul_hwp = open_document(AFTER_HWP).unwrap();
        let expected = captions(&hangul_hwp);
        assert_eq!(expected.len(), 5, "{expected:#?}");
        for (line, text) in expected.iter().zip(["그림 1", "수식 1", "그림 2", "표 1", "수식 2"]) {
            assert!(line.contains(&format!("'{text}'")) && line.contains("Bottom width 8504 gap 850 full false"), "{line}");
        }
        assert_eq!(captions(&open_document(AFTER_HWPX).unwrap()), expected, "Hangul's two saves agree");
        let hangul_tags = caption_tags(&rhwp::parser::hwpx::reader::HwpxReader::open(AFTER_HWPX).unwrap().read_file("Contents/section0.xml").unwrap());
        assert_eq!(hangul_tags.len(), 5);
        let hangul_headers = hwp_caption_headers(AFTER_HWP);
        assert_eq!(hangul_headers.len(), 5);
        let hangul_lines = lines(&hangul_hwp);
        let hangul_placed = placed(&hangul_hwp);
        assert_eq!(hangul_placed.len(), 10, "{hangul_placed:?}");
        let hangul_flags = hwp_caption_flags(AFTER_HWP);
        assert_eq!(hangul_flags.iter().filter(|(_, flag)| *flag).count(), 5, "{hangul_flags:?}");

        for (format, before) in [(DocumentFormat::Hwp, BEFORE_HWP), (DocumentFormat::Hwpx, BEFORE_HWPX)] {
            let mut document = open_document(before).unwrap();
            let sizes: Vec<String> = captions(&document).iter().map(|line| line.split(" |").next().unwrap().to_owned()).collect();
            for address in objects(&document) {
                document.create_object_caption(address, "").unwrap_or_else(|error| panic!("{format:?} {address:?}: {error:?}"));
                assert_eq!(document.create_object_caption(address, ""), Err(EditDocumentError::UnsupportedContent), "{format:?}: one caption");
            }
            let made = captions(&document);
            assert_eq!(made, expected, "{format:?}");
            assert_eq!(lines(&document), hangul_lines, "{format:?}: the lines as Hangul stores them");
            for (line, size) in made.iter().zip(&sizes) {
                assert!(line.starts_with(size.as_str()), "{format:?}: {line} was {size}");
            }
            let hwp = document.encode(DocumentFormat::Hwp).unwrap();
            let hwpx = document.encode(DocumentFormat::Hwpx).unwrap();
            assert_eq!(captions(&open_document(&hwp).unwrap()), expected, "{format:?} saved as HWP");
            assert_eq!(captions(&open_document(&hwpx).unwrap()), expected, "{format:?} saved as HWPX");
            assert_eq!(hwp_caption_headers(&hwp), hangul_headers, "{format:?}: HWP caption records");
            assert_eq!(hwp_caption_flags(&hwp), hangul_flags, "{format:?}: HWP caption flags");
            let section = rhwp::parser::hwpx::reader::HwpxReader::open(&hwpx).unwrap().read_file("Contents/section0.xml").unwrap();
            assert_eq!(caption_tags(&section), hangul_tags, "{format:?}: HWPX caption elements");
            assert_eq!(placed(&document), hangul_placed, "{format:?}: page 1 as Jueony draws Hangul's document");
        }
    }
}

#[cfg(test)]
mod made_object_tests {
    use super::object_tests_support::{caption_texts, objects};
    use crate::{new_document, open_document, BodyParagraph, DocumentEdit, DocumentFormat, NewDocument, PageLength, TextPosition};

    /// Jueony's own pictures, equations and drawn shapes (a rectangle and a 가로 글상자) take 캡션
    /// 넣기 too: "그림 n" for the picture and the shapes (their 번호 종류 is 그림) and "수식 n"
    /// for the equation, which both formats keep. Hangul's COM automation draws no shapes, so
    /// the shapes follow the rule measured on pictures.
    #[test]
    fn jueonys_own_objects_take_default_captions_in_both_formats() {
        let mut document = new_document(NewDocument::default()).unwrap();
        let at = TextPosition { paragraph: BodyParagraph { section: 0, paragraph: 0 }, byte: 0 };
        let png = include_bytes!("../../tests/fixtures/hangul-object-captions.hwpx");
        let png = {
            let mut reader = rhwp::parser::hwpx::reader::HwpxReader::open(png).unwrap();
            reader.read_file_bytes("BinData/image1.png").unwrap()
        };
        document.inner.core.split_paragraph_native(0, 0, 0, None).unwrap();
        document.inner.core.split_paragraph_native(0, 0, 0, None).unwrap();
        document.insert_inline_png(at, PageLength(4500), PageLength(3000), &png).unwrap();
        let second = TextPosition { paragraph: BodyParagraph { section: 0, paragraph: 1 }, byte: 0 };
        document.insert_clipboard_equation(second, DocumentFormat::Hwpx, "a+b").unwrap();
        let at = TextPosition { paragraph: BodyParagraph { section: 0, paragraph: 2 }, byte: 0 };
        for kind in [1, 0] {
            document.apply(DocumentEdit::InsertShape { at, kind, size: (PageLength(11339), PageLength(8504)), offset: (PageLength(0), PageLength(0)), text: "" }).unwrap();
        }
        for address in objects(&document) {
            document.create_object_caption(address, "").unwrap();
        }
        let mut expected = caption_texts(&document);
        expected.sort();
        assert_eq!(expected, ["equation: 수식 1", "picture: 그림 1", "rectangle: 그림 2", "text box: 그림 3"]);
        for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            let mut saved = caption_texts(&open_document(&document.encode(format).unwrap()).unwrap());
            saved.sort();
            assert_eq!(saved, expected, "{format:?}");
        }
    }
}

#[cfg(test)]
mod object_tests_support {
    use super::caption_slot;
    use crate::{BodyObjectAddress, BodyParagraph};
    use rhwp::model::control::Control;

    pub(super) fn objects(document: &crate::Document) -> Vec<BodyObjectAddress> {
        document.inner.core.document().sections[0].paragraphs.iter().enumerate().flat_map(|(paragraph, host)| {
            host.controls.iter().enumerate().filter(|(_, control)| caption_slot(control).is_some())
                .map(move |(control, _)| BodyObjectAddress { anchor: BodyParagraph { section: 0, paragraph }, control })
        }).collect()
    }

    pub(super) fn caption_texts(document: &crate::Document) -> Vec<String> {
        use rhwp::model::shape::ShapeObject;
        document.inner.core.document().sections[0].paragraphs.iter().flat_map(|host| &host.controls).filter_map(|control| {
            let caption = caption_slot(control).and_then(|(_, caption)| caption)?;
            let kind = match control {
                Control::Picture(_) => "picture",
                Control::Equation(_) => "equation",
                Control::Shape(shape) => match shape.as_ref() {
                    ShapeObject::Rectangle(rectangle) if rectangle.drawing.text_box.is_some() => "text box",
                    ShapeObject::Rectangle(_) => "rectangle",
                    _ => "shape",
                },
                _ => "table",
            };
            Some(format!("{kind}: {}", caption.paragraphs.iter().map(|line| line.text.as_str()).collect::<Vec<_>>().join("/")))
        }).collect()
    }
}
