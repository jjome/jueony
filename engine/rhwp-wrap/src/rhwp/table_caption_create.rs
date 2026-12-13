//! 캡션 넣기 on a table in the body: a one-paragraph caption under it in the document's 캡션
//! style, as Hangul's 캡션 넣기 makes for a table that has none.
use super::*;
use super::preservation::{copy_section_model, raw_section_can_rebuild};
use ::rhwp::model::paragraph::CharShapeRef;
use ::rhwp::model::raw_provenance::record_digest;
use ::rhwp::model::shape::{Caption, CaptionDirection, ObjectNumberingType};
use crate::TableAddress;

/// The table header bit that says a caption follows.
const CAPTION_FLAG: u32 = 1 << 29;

impl EngineDocument {
    pub(crate) fn create_table_caption(&mut self, owner: TableAddress, text: &str) -> Result<(), EditDocumentError> {
        use EditDocumentError::{EditFailed, InvalidRange, RecoveryFailed, UnsupportedContent};
        // An empty text takes Hangul's default, which follows the table's 번호 종류 (measured
        // 12-13): 표, 그림 or 수식 and the number of captioned tables of that kind up to this one
        // (tables of other kinds do not count), or an empty caption for a table numbered as none.
        let numbered;
        let default = text.is_empty();
        let text = if default {
            let place = (owner.anchor.section, owner.anchor.paragraph, owner.control);
            let kind = body_table(&self.core, owner).ok_or(InvalidRange)?.common.numbering_type;
            let before = self.core.document().sections.iter().enumerate().flat_map(|(section, body)| {
                body.paragraphs.iter().enumerate().flat_map(move |(paragraph, host)| {
                    host.controls.iter().enumerate().map(move |(control, item)| ((section, paragraph, control), item))
                })
            }).filter(|(at, item)| *at < place && matches!(item, Control::Table(table)
                if table.caption.is_some() && table.common.numbering_type == kind)).count();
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
        let BodyParagraph { section, paragraph } = owner.anchor;
        let original = self.core.document();
        let source = original.sections.get(section).ok_or(InvalidRange)?;
        if !raw_section_can_rebuild(source, &copy_section_model(source)) {
            return Err(UnsupportedContent);
        }
        let texts: Vec<String> = source.paragraphs.iter().map(|paragraph| paragraph.text.clone()).collect();
        let mut staged = original.clone();
        let styles = &staged.doc_info.styles;
        let style = styles.iter().find(|style| style.style_type == 0 && style.local_name == "캡션")
            .or_else(|| styles.iter().find(|style| style.style_type == 0))
            .ok_or(UnsupportedContent)?;
        let (para_shape_id, char_shape_id) = (style.para_shape_id, u32::from(style.char_shape_id));
        let target = &mut staged.sections[section];
        let Some(Control::Table(table)) = target.paragraphs.get_mut(paragraph)
            .and_then(|host| host.controls.get_mut(owner.control)) else {
            return Err(InvalidRange);
        };
        let flags = table.common.attr;
        // An HWP table header carries the flags twice; both must agree before one changes.
        let hwp_header = !table.raw_ctrl_data.is_empty();
        if table.caption.is_some() || table.common.locked || flags & CAPTION_FLAG != 0
            || (hwp_header && (table.attr != flags || table.raw_ctrl_data.get(..4) != Some(flags.to_le_bytes().as_slice())))
        {
            return Err(UnsupportedContent);
        }
        let mut line = ::rhwp::model::paragraph::Paragraph::new_empty();
        line.para_shape_id = para_shape_id;
        line.char_shapes.push(CharShapeRef { start_pos: 0, char_shape_id });
        line.insert_text_at(0, text);
        let width = table.common.width;
        table.caption = Some(Caption {
            direction: CaptionDirection::Bottom, width, max_width: width, spacing: 283, paragraphs: vec![line], ..Default::default()
        });
        table.common.attr |= CAPTION_FLAG;
        if hwp_header {
            table.attr = table.common.attr;
            table.raw_ctrl_data[..4].copy_from_slice(&table.common.attr.to_le_bytes());
            table.raw_ctrl_seal = Some(record_digest(&table.common));
        }
        target.raw_stream = None;
        target.raw_provenance = None;

        // The caption is there with its text, the body text is as it was, and both formats keep
        // both after a save.
        let check = |candidate: &DocumentCore| -> Result<(), EditDocumentError> {
            let table = body_table(candidate, owner).ok_or(EditFailed)?;
            let caption = table.caption.as_ref().ok_or(EditFailed)?;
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
        let result = verify(self);
        if result.is_err() && self.restore_checkpoint(&checkpoint).is_err() {
            return Err(RecoveryFailed);
        }
        self.discard_checkpoint(&checkpoint).map_err(|_| RecoveryFailed)?;
        result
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
