//! 하이퍼링크: links a run of body text to a web address, as Hangul's 하이퍼링크 dialog does.

use ::rhwp::document_core::hyperlink::HyperlinkTarget;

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

