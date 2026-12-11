//! 캡션 넣기 on a table in the body: a one-paragraph caption under it in the document's 캡션
//! style, as Hangul's 캡션 넣기 makes for a table that has none.
use super::*;
use super::preservation::{copy_section_model, raw_section_can_rebuild};
use ::rhwp::model::paragraph::CharShapeRef;
use ::rhwp::model::raw_provenance::record_digest;
use ::rhwp::model::shape::{Caption, CaptionDirection};
use crate::TableAddress;

/// The table header bit that says a caption follows.
const CAPTION_FLAG: u32 = 1 << 29;

impl EngineDocument {
    pub(crate) fn create_table_caption(&mut self, owner: TableAddress, text: &str) -> Result<(), EditDocumentError> {
        use EditDocumentError::{EditFailed, InvalidRange, RecoveryFailed, UnsupportedContent};
        // An empty text takes Hangul's default: 표 and the number of captioned tables up to this one.
        let numbered;
        let text = if text.is_empty() {
            let place = (owner.anchor.section, owner.anchor.paragraph, owner.control);
            let before = self.core.document().sections.iter().enumerate().flat_map(|(section, body)| {
                body.paragraphs.iter().enumerate().flat_map(move |(paragraph, host)| {
                    host.controls.iter().enumerate().map(move |(control, item)| ((section, paragraph, control), item))
                })
            }).filter(|(at, item)| *at < place && matches!(item, Control::Table(table) if table.caption.is_some())).count();
            numbered = format!("표 {}", before + 1);
            numbered.as_str()
        } else {
            text
        };
        if text.is_empty() || text.trim() != text || text.chars().count() > 160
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
}
