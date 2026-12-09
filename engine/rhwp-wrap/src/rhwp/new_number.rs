//! 새 번호로 시작: restarts page, note, picture, table or equation numbering at the caret.

use ::rhwp::model::control::{AutoNumberType, Control};

use super::{typable_paragraph, EngineDocument};
use crate::{AppliedEdit, EditDocumentError, TextPosition};

/// The kinds in Hangul's dialog order: 쪽, 각주, 미주, 그림, 표, 수식 번호.
fn number_type(kind: u8) -> Option<AutoNumberType> {
    Some(match kind {
        0 => AutoNumberType::Page,
        1 => AutoNumberType::Footnote,
        2 => AutoNumberType::Endnote,
        3 => AutoNumberType::Picture,
        4 => AutoNumberType::Table,
        5 => AutoNumberType::Equation,
        _ => return None,
    })
}

impl EngineDocument {
    pub(super) fn insert_new_number(&mut self, at: TextPosition, kind: u8, start: u16) -> Result<AppliedEdit, EditDocumentError> {
        let number_type = number_type(kind).ok_or(EditDocumentError::InvalidRange)?;
        if start == 0 {
            return Err(EditDocumentError::InvalidRange);
        }
        let target = at.paragraph;
        let scalar = typable_paragraph(&self.core, target, &(at.byte..at.byte))?
            .text.get(..at.byte).ok_or(EditDocumentError::InvalidRange)?.chars().count();
        let before = self.new_numbers(target).len();
        let links = super::control_codes::field_ids(&self.core, target);
        self.atomic_edit(|core| {
            let response = core.insert_new_number_native(target.section, target.paragraph, scalar, start)
                .map_err(|_| EditDocumentError::EditFailed)?;
            let index: usize = response.split("\"controlIdx\":").nth(1)
                .and_then(|rest| rest.split(|c: char| !c.is_ascii_digit()).next())
                .and_then(|digits| digits.parse().ok())
                .ok_or(EditDocumentError::EditFailed)?;
            let paragraph = core.document_mut().sections.get_mut(target.section)
                .and_then(|section| section.paragraphs.get_mut(target.paragraph))
                .ok_or(EditDocumentError::EditFailed)?;
            match paragraph.controls.get_mut(index) {
                Some(Control::NewNumber(number)) if number.number == start => number.number_type = number_type,
                _ => return Err(EditDocumentError::EditFailed),
            }
            super::control_codes::repoint_field_ranges(core, target, &links)?;
            Ok(())
        })?;
        if self.new_numbers(target).len() != before + 1 {
            return Err(EditDocumentError::EditFailed);
        }
        Ok(AppliedEdit { changed: true, affected_from: target, insertion_end: None })
    }

    /// Each 새 번호 in a body paragraph: its kind (dialog order) and starting number.
    pub(crate) fn new_numbers(&self, target: crate::BodyParagraph) -> Vec<(u8, u16)> {
        let Some(paragraph) = super::body_paragraph(&self.core, target) else { return Vec::new() };
        paragraph.controls.iter().filter_map(|control| match control {
            Control::NewNumber(number) => (0..6).find(|&kind| number_type(kind) == Some(number.number_type)).map(|kind| (kind, number.number)),
            _ => None,
        }).collect()
    }
}

#[cfg(test)]
mod tests {
    use crate::{new_document, open_document, BodyParagraph, DocumentEdit, DocumentFormat, NewDocument, TextPosition, TextRange};

    #[test]
    fn a_new_number_keeps_its_kind_and_start_and_the_line_stays_editable() {
        let mut document = new_document(NewDocument::default()).unwrap();
        let paragraph = BodyParagraph { section: 0, paragraph: 0 };
        document.apply(DocumentEdit::ReplaceText { range: TextRange { paragraph, bytes: 0..0 }, replacement: "가나" }).unwrap();
        assert!(document.apply(DocumentEdit::InsertNewNumber { at: TextPosition { paragraph, byte: 0 }, kind: 6, start: 1 }).is_err());
        document.apply(DocumentEdit::InsertNewNumber { at: TextPosition { paragraph, byte: 0 }, kind: 4, start: 7 }).unwrap();
        assert_eq!(document.new_numbers(paragraph), vec![(4, 7)]);
        document.apply(DocumentEdit::ReplaceText { range: TextRange { paragraph, bytes: "가나".len().."가나".len() }, replacement: "다" }).unwrap();
        assert_eq!(document.paragraph_text(paragraph).unwrap(), "가나다");
        assert!(document.caret_rect(TextPosition { paragraph, byte: "가".len() }).is_ok());
        for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            let reopened = open_document(&document.encode(format).unwrap()).unwrap();
            assert_eq!(reopened.new_numbers(paragraph), vec![(4, 7)], "{format:?}");
        }
    }

    /// 미리 보기 이미지 저장: the PNG set before saving is the reopened file's preview, in both
    /// formats, and the text is untouched.
    #[test]
    fn a_preview_picture_is_saved_in_both_formats() {
        let mut document = new_document(NewDocument::default()).unwrap();
        let first = BodyParagraph { section: 0, paragraph: 0 };
        document.apply(DocumentEdit::ReplaceText { range: TextRange { paragraph: first, bytes: 0..0 }, replacement: "미리 보기" }).unwrap();
        let png = vec![0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A, 0, 0, 0, 13, b'I', b'H', b'D', b'R', 0, 0, 0, 8, 0, 0, 0, 8, 8, 2, 0, 0, 0];
        document.set_preview_png(png.clone());
        assert_eq!(document.preview_png(), Some(png.clone()));
        for format in [crate::DocumentFormat::Hwp, crate::DocumentFormat::Hwpx] {
            let reopened = crate::open_document(&document.encode(format).unwrap()).unwrap();
            assert_eq!(reopened.preview_png(), Some(png.clone()), "{format:?}");
            assert_eq!(reopened.paragraph_text(first).unwrap(), "미리 보기", "{format:?}");
        }
    }

    /// 인터넷 문서: one HTML page holding every page, with an escaped title and the body text.
    #[test]
    fn html_export_holds_every_page() {
        let mut document = new_document(NewDocument::default()).unwrap();
        let first = BodyParagraph { section: 0, paragraph: 0 };
        document.apply(DocumentEdit::ReplaceText { range: TextRange { paragraph: first, bytes: 0..0 }, replacement: "인터넷" }).unwrap();
        document.insert_page_break(TextPosition { paragraph: first, byte: "인터넷".len() }).unwrap();
        let html = document.export_html("보고서 <초안>").unwrap();
        assert!(html.starts_with("<!DOCTYPE html>"));
        assert!(html.contains("<title>보고서 &lt;초안&gt;</title>"));
        assert_eq!(html.matches("class=\"hwp-page\"").count(), 2);
        assert!(html.contains('인') && html.contains('넷'), "the text is in the page");
        assert!(html.trim_end().ends_with("</html>"));
    }

    /// 인쇄's 쪽 번호 기준으로 인쇄 reads the number each page prints, which 쪽 새 번호 restarts.
    #[test]
    fn printed_page_numbers_follow_a_new_page_number() {
        let mut document = new_document(NewDocument::default()).unwrap();
        let first = BodyParagraph { section: 0, paragraph: 0 };
        document.apply(DocumentEdit::ReplaceText { range: TextRange { paragraph: first, bytes: 0..0 }, replacement: "가" }).unwrap();
        document.insert_page_break(TextPosition { paragraph: first, byte: "가".len() }).unwrap();
        assert_eq!(document.printed_page_numbers(), Some(vec![1, 2]));
        let second = BodyParagraph { section: 0, paragraph: 1 };
        document.apply(DocumentEdit::InsertNewNumber { at: TextPosition { paragraph: second, byte: 0 }, kind: 0, start: 7 }).unwrap();
        assert_eq!(document.printed_page_numbers(), Some(vec![1, 7]));
    }
}
