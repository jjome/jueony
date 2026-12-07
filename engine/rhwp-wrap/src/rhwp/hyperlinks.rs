//! 하이퍼링크: links a run of body text to a web address, as Hangul's 하이퍼링크 dialog does.

use ::rhwp::document_core::hyperlink::HyperlinkTarget;

use ::rhwp::model::control::{Control, FieldType};

use super::{typable_paragraph, EngineDocument};
use crate::{AppliedEdit, EditDocumentError, TextRange};

impl EngineDocument {
    pub(super) fn insert_hyperlink(&mut self, range: TextRange, uri: &str) -> Result<AppliedEdit, EditDocumentError> {
        let target = range.paragraph;
        let paragraph = typable_paragraph(&self.core, target, &range.bytes)?;
        let scalar = |byte: usize| paragraph.text.get(..byte).map(|prefix| prefix.chars().count());
        let (Some(start), Some(end)) = (scalar(range.bytes.start), scalar(range.bytes.end)) else {
            return Err(EditDocumentError::InvalidRange);
        };
        if start >= end {
            return Err(EditDocumentError::InvalidRange);
        }
        self.atomic_edit(|core| {
            core.insert_hyperlink_native(&HyperlinkTarget::body(target.section, target.paragraph), start, end, uri)
                .map_err(|_| EditDocumentError::EditFailed)?;
            // Hangul shows a new link in blue with a blue underline.
            core.apply_char_format_native(target.section, target.paragraph, start, end,
                r##"{"textColor":"#0000FF","underline":true,"underlineType":"Bottom","underlineColor":"#0000FF"}"##)
                .map(|_| ())
                .map_err(|_| EditDocumentError::EditFailed)
        })?;
        Ok(AppliedEdit { changed: true, affected_from: target, insertion_end: None })
    }

    /// The web addresses linked in a body paragraph, with their byte ranges.
    pub(crate) fn body_hyperlinks(&self, target: crate::BodyParagraph) -> Vec<(std::ops::Range<usize>, String)> {
        let Some(paragraph) = super::body_paragraph(&self.core, target) else { return Vec::new() };
        let Ok(links) = self.core.hyperlinks_native(&HyperlinkTarget::body(target.section, target.paragraph)) else { return Vec::new() };
        let byte = |scalar: usize| paragraph.text.char_indices().map(|(at, _)| at).chain(std::iter::once(paragraph.text.len())).nth(scalar);
        links.into_iter().filter_map(|link| Some((byte(link.start)?..byte(link.end)?, link.uri))).collect()
    }
}

#[cfg(test)]
mod tests {
    use crate::{new_document, open_document, BodyParagraph, DocumentEdit, DocumentFormat, NewDocument, TextPosition, TextRange};

    #[test]
    fn linked_text_keeps_its_address_and_stays_editable_in_both_formats() {
        let mut document = new_document(NewDocument::default()).unwrap();
        let paragraph = BodyParagraph { section: 0, paragraph: 0 };
        document.apply(DocumentEdit::ReplaceText { range: TextRange { paragraph, bytes: 0..0 }, replacement: "가 주어니 나" }).unwrap();
        let link = "가 ".len().."가 주어니".len();
        assert!(document.apply(DocumentEdit::InsertHyperlink { range: TextRange { paragraph, bytes: link.clone() }, uri: "ftp://x" }).is_err());
        document.apply(DocumentEdit::InsertHyperlink { range: TextRange { paragraph, bytes: link.clone() }, uri: "https://example.com/a" }).unwrap();
        assert_eq!(document.body_hyperlinks(paragraph), vec![(link.clone(), "https://example.com/a".to_owned())]);
        let page = document.layout(crate::PageRange(0..1)).unwrap().pages.remove(0);
        let linked = page.text.iter().find(|run| run.text.contains("주어니")).unwrap();
        assert_eq!(linked.color, [0, 0, 255]);
        assert_ne!(linked.underline, crate::BodyUnderline::Off);
        assert!(page.text.iter().any(|run| run.text.starts_with('가') && run.color == [0, 0, 0]));
        // Text before the link can still be typed, and the caret is placed on that line.
        document.apply(DocumentEdit::ReplaceText { range: TextRange { paragraph, bytes: 0..0 }, replacement: "첫" }).unwrap();
        assert!(document.caret_rect(TextPosition { paragraph, byte: 0 }).is_ok());
        let moved = link.start + "첫".len()..link.end + "첫".len();
        // Enter after the link keeps it on its line; Enter before it carries it to the next.
        let end = document.paragraph_text(paragraph).unwrap().len();
        document.apply(DocumentEdit::SplitParagraph { at: TextPosition { paragraph, byte: end } }).unwrap();
        assert_eq!(document.body_hyperlinks(paragraph), vec![(moved.clone(), "https://example.com/a".to_owned())]);
        let second = BodyParagraph { section: 0, paragraph: 1 };
        document.apply(DocumentEdit::ReplaceText { range: TextRange { paragraph: second, bytes: 0..0 }, replacement: "다음" }).unwrap();
        document.apply(DocumentEdit::SplitParagraph { at: TextPosition { paragraph, byte: "첫".len() } }).unwrap();
        assert_eq!(document.paragraph_text(paragraph).unwrap(), "첫");
        assert_eq!(document.body_hyperlinks(second), vec![(link.clone(), "https://example.com/a".to_owned())]);
        document.apply(DocumentEdit::JoinParagraphs { first: paragraph }).unwrap_or_else(|_| panic!("join back"));
        assert_eq!(document.body_hyperlinks(paragraph), vec![(moved.clone(), "https://example.com/a".to_owned())]);
        // 글자 색 still works on a linked line, outside and over the link.
        document.set_body_text_color(TextRange { paragraph, bytes: 0.."첫".len() }, [255, 0, 0]).unwrap();
        assert_eq!(document.body_text_color_at(TextPosition { paragraph, byte: 0 }).unwrap()[..3], [255, 0, 0]);
        assert_eq!(document.body_hyperlinks(paragraph), vec![(moved.clone(), "https://example.com/a".to_owned())]);
        for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            let reopened = open_document(&document.encode(format).unwrap()).unwrap();
            assert_eq!(reopened.paragraph_text(paragraph).unwrap(), "첫가 주어니 나", "{format:?}");
            assert_eq!(reopened.body_hyperlinks(paragraph), vec![(moved.clone(), "https://example.com/a".to_owned())], "{format:?}");
        }
    }

    #[test]
    fn highlight_shades_runs_and_white_removes_it() {
        let mut document = new_document(NewDocument::default()).unwrap();
        let paragraph = BodyParagraph { section: 0, paragraph: 0 };
        document.apply(DocumentEdit::ReplaceText { range: TextRange { paragraph, bytes: 0..0 }, replacement: "가나다" }).unwrap();
        let middle = TextRange { paragraph, bytes: "가".len().."가나".len() };
        document.set_body_shade_color(middle.clone(), [255, 255, 0]).unwrap();
        let page = document.layout(crate::PageRange(0..1)).unwrap().pages.remove(0);
        assert_eq!(page.text.iter().filter(|run| run.highlight == Some([255, 255, 0])).map(|run| run.text.as_str()).collect::<String>(), "나");
        for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            let reopened = open_document(&document.encode(format).unwrap()).unwrap();
            assert_eq!(reopened.body_shade_color_at(TextPosition { paragraph, byte: "가".len() }).unwrap()[..3], [255, 255, 0], "{format:?}");
        }
        document.set_body_shade_color(middle, [255, 255, 255]).unwrap();
        let page = document.layout(crate::PageRange(0..1)).unwrap().pages.remove(0);
        assert!(page.text.iter().all(|run| run.highlight.is_none()));
    }
}

#[cfg(test)]
mod tab_tests {
    use crate::{new_document, open_document, BodyParagraph, DocumentEdit, DocumentFormat, NewDocument, TextPosition, TextRange};

    #[test]
    fn a_right_tab_with_a_dot_leader_places_the_page_number_at_the_edge() {
        let mut document = new_document(NewDocument::default()).unwrap();
        let paragraph = BodyParagraph { section: 0, paragraph: 0 };
        let tabs = crate::ParagraphTabs { stops: vec![crate::ParagraphTabStop { position: 42520, alignment: 1, leader: 3 }], auto_left: false, auto_right: false };
        document.set_body_paragraph_tabs(paragraph, tabs).unwrap();
        document.apply(DocumentEdit::ReplaceText { range: TextRange { paragraph, bytes: 0..0 }, replacement: "제목	3" }).unwrap();
        let page = document.layout(crate::PageRange(0..1)).unwrap().pages.remove(0);
        let title = page.text.iter().find(|run| run.text == "제목").expect("title run");
        let number = page.text.iter().find(|run| run.text == "3").expect("page number run");
        let dots = page.text.iter().find(|run| run.text.starts_with("․․")).expect("dot leader");
        assert!(dots.bounds.x + dots.bounds.width <= number.bounds.x, "the leader stops before the number");
        assert!(dots.bounds.x >= title.bounds.x + title.bounds.width - 1.0);
        // The number sits near the right edge of the 150 mm body, far past the title.
        assert!(number.bounds.x > title.bounds.x + 400.0, "{:?} {:?}", title.bounds, number.bounds);
    }

    #[test]
    fn a_typed_tab_stays_through_enter_backspace_formatting_and_both_formats() {
        let mut document = new_document(NewDocument::default()).unwrap();
        let [first, second] = [0, 1].map(|paragraph| BodyParagraph { section: 0, paragraph });
        document.apply(DocumentEdit::ReplaceText { range: TextRange { paragraph: first, bytes: 0..0 }, replacement: "제목\t3" }).unwrap();
        assert_eq!(document.paragraph_text(first).unwrap(), "제목\t3");
        document.apply(DocumentEdit::SplitParagraph { at: TextPosition { paragraph: first, byte: "제목\t3".len() } }).unwrap();
        document.apply(DocumentEdit::ReplaceText { range: TextRange { paragraph: second, bytes: 0..0 }, replacement: "둘째\t7" }).unwrap();
        document.set_body_text_color(TextRange { paragraph: first, bytes: 0.."제목".len() }, [0, 0, 255]).unwrap();
        for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            let reopened = open_document(&document.encode(format).unwrap()).unwrap();
            assert_eq!(reopened.paragraph_text(first).unwrap(), "제목\t3", "{format:?}");
            assert_eq!(reopened.paragraph_text(second).unwrap(), "둘째\t7", "{format:?}");
        }
        document.apply(DocumentEdit::JoinParagraphs { first }).unwrap();
        assert_eq!(document.paragraph_text(first).unwrap(), "제목\t3둘째\t7");
        // Erasing the tab itself works too.
        let tab = "제목".len();
        document.apply(DocumentEdit::ReplaceText { range: TextRange { paragraph: first, bytes: tab..tab + 1 }, replacement: " " }).unwrap();
        assert_eq!(document.paragraph_text(first).unwrap(), "제목 3둘째\t7");
    }
}


/// Hangul's 교정 부호 kinds Jueony places: the field command and its HWPX field type.
pub(crate) const PROOF_MARKS: [(&str, &str); 1] = [
    // 뺌표: the text is marked to be taken out, as Hangul saves it.
    ("$RevisionClipping;", "PROOFREADING_MARKS_CLIPPING"),
];

impl EngineDocument {
    /// 교정 부호: marks a run of body text with proofreading mark `kind` (see `PROOF_MARKS`).
    /// The text stays; the mark is a field around it, as Hangul stores it.
    pub(super) fn insert_proof_mark(&mut self, range: TextRange, kind: u8) -> Result<AppliedEdit, EditDocumentError> {
        let (command, raw_type) = *PROOF_MARKS.get(usize::from(kind)).ok_or(EditDocumentError::InvalidRange)?;
        let target = range.paragraph;
        let paragraph = typable_paragraph(&self.core, target, &range.bytes)?;
        let scalar = |byte: usize| paragraph.text.get(..byte).map(|prefix| prefix.chars().count());
        let (Some(start), Some(end)) = (scalar(range.bytes.start), scalar(range.bytes.end)) else {
            return Err(EditDocumentError::InvalidRange);
        };
        if start >= end {
            return Err(EditDocumentError::InvalidRange);
        }
        let before: Vec<u32> = super::control_codes::field_ids(&self.core, target).into_iter().flatten().collect();
        // Hangul numbers its proofreading marks across the document from 1.
        let number = 1 + self.core.document().sections.iter().flat_map(|section| section.paragraphs.iter())
            .flat_map(|paragraph| paragraph.controls.iter())
            .filter(|control| matches!(control, Control::Field(field) if PROOF_MARKS.iter().any(|(command, _)| field.command == *command)))
            .count();
        self.atomic_edit(|core| {
            // The core wraps a range in a field through its link command; the new field is
            // then given the proofreading mark's identity.
            core.insert_hyperlink_native(&HyperlinkTarget::body(target.section, target.paragraph), start, end, "http://proof.invalid")
                .map_err(|_| EditDocumentError::EditFailed)?;
            let paragraph = core.document_mut().sections.get_mut(target.section)
                .and_then(|section| section.paragraphs.get_mut(target.paragraph))
                .ok_or(EditDocumentError::EditFailed)?;
            let field = paragraph.controls.iter_mut().find_map(|control| match control {
                Control::Field(field) if !before.contains(&field.field_id) => Some(field),
                _ => None,
            }).ok_or(EditDocumentError::EditFailed)?;
            field.field_type = FieldType::Unknown;
            // '%%*C': the code Hangul gives a 뺌표 in the paragraph text; the core writes the
            // field's own ID there, and Hangul ignores the mark without it.
            field.ctrl_id = 0x2525_2a43;
            field.command = command.to_owned();
            field.raw_type = Some(raw_type.to_owned());
            field.ctrl_data_name = None;
            // Hangul writes the mark with only its dirty bit (0x8000) set.
            field.properties = 0x8000;
            field.memo_index = number.try_into().map_err(|_| EditDocumentError::EditFailed)?;
            // Hangul gives these fields large instance-like IDs.
            field.field_id = 0x4B70_0000 + field.memo_index;
            Ok(())
        })?;
        Ok(AppliedEdit { changed: true, affected_from: target, insertion_end: None })
    }

    /// The proofreading marks in a body paragraph: byte range and kind.
    pub(crate) fn body_proof_marks(&self, target: crate::BodyParagraph) -> Vec<(std::ops::Range<usize>, u8)> {
        let Some(paragraph) = super::body_paragraph(&self.core, target) else { return Vec::new() };
        let byte = |scalar: usize| paragraph.text.char_indices().map(|(at, _)| at).chain(std::iter::once(paragraph.text.len())).nth(scalar);
        paragraph.field_ranges.iter().filter_map(|range| {
            let Some(Control::Field(field)) = paragraph.controls.get(range.control_idx) else { return None };
            let kind = PROOF_MARKS.iter().position(|(command, _)| field.command == *command)?;
            Some((byte(range.start_char_idx)?..byte(range.end_char_idx)?, kind as u8))
        }).collect()
    }
}

#[cfg(test)]
mod proof_tests {
    use crate::{new_document, open_document, BodyParagraph, DocumentEdit, DocumentFormat, NewDocument, TextRange};

    #[test]
    fn a_delete_mark_wraps_the_text_and_survives_saving() {
        let mut seed = new_document(NewDocument::default()).unwrap();
        let body = BodyParagraph { section: 0, paragraph: 0 };
        seed.apply(DocumentEdit::ReplaceText { range: TextRange { paragraph: body, bytes: 0..0 }, replacement: "교정 부호 시험" }).unwrap();
        seed.apply(DocumentEdit::InsertProofMark { range: TextRange { paragraph: body, bytes: 7..13 }, kind: 0 }).unwrap();
        assert_eq!(seed.inner.body_proof_marks(body), vec![(7..13, 0)]);
        for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            let reopened = open_document(&seed.encode(format).unwrap()).unwrap();
            assert_eq!(reopened.paragraph_text(body).unwrap(), "교정 부호 시험", "{format:?}");
            assert_eq!(reopened.inner.body_proof_marks(body), vec![(7..13, 0)], "{format:?}");
            assert!(reopened.inner.body_hyperlinks(body).is_empty(), "{format:?}");
        }
    }
}

