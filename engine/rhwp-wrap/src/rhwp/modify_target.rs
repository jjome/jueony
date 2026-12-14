//! 고치기 (Ctrl+N,K, 편집 > 고치기): what Hangul edits from the caret.
//!
//! Hangul 2024's help lists the kinds (그림, 표, 글상자, 그리기 개체, 수식, 글맵시, 머리말·꼬리말,
//! 글자 겹치기, 각주·미주, 덧말, 쪽 번호 위치, 감추기, 필드 입력, 숨은 설명, 색인 표시, 하이퍼링크,
//! 책갈피, 상호 참조, 메일 머지 표시, 계산식): the one right at the caret, or else the first met going
//! back from the caret. A private Hangul (12-14, `ModifyCtrl`) opened 덧말 편집 from right before
//! and right after a 덧말, from later in its paragraph and from the next paragraph, and did
//! nothing, without a message, in a paragraph with no such control before the caret.

use ::rhwp::model::control::{Control, FieldType};

use super::{body_paragraph, EngineDocument};
use crate::{BodyParagraph, ModifyKind, ModifyTarget, TextPosition};

fn kind_of(control: &Control) -> Option<ModifyKind> {
    Some(match control {
        Control::Table(_) => ModifyKind::Table,
        Control::Picture(_) => ModifyKind::Picture,
        Control::Equation(_) => ModifyKind::Equation,
        Control::Shape(_) => ModifyKind::Shape,
        Control::Header(_) => ModifyKind::Header,
        Control::Footer(_) => ModifyKind::Footer,
        Control::Footnote(_) => ModifyKind::Footnote,
        Control::Endnote(_) => ModifyKind::Endnote,
        Control::CharOverlap(_) => ModifyKind::CharOverlap,
        Control::Ruby(_) => ModifyKind::Ruby,
        Control::PageNumberPos(_) => ModifyKind::PageNumberPosition,
        Control::PageHide(_) => ModifyKind::PageHide,
        Control::HiddenComment(_) => ModifyKind::HiddenComment,
        Control::IndexMark(_) => ModifyKind::IndexMark,
        Control::Bookmark(_) => ModifyKind::Bookmark,
        Control::Hyperlink(_) => ModifyKind::Hyperlink,
        Control::Field(field) => match field.field_type {
            FieldType::Hyperlink => ModifyKind::Hyperlink,
            FieldType::Bookmark => ModifyKind::Bookmark,
            FieldType::ClickHere => ModifyKind::ClickHere,
            FieldType::Date | FieldType::DocDate | FieldType::Path | FieldType::Summary | FieldType::UserInfo => ModifyKind::FieldInput,
            FieldType::CrossRef => ModifyKind::CrossReference,
            FieldType::Formula => ModifyKind::Formula,
            FieldType::MailMerge => ModifyKind::MailMerge,
            _ => return None,
        },
        _ => return None,
    })
}

fn byte_at(text: &str, scalar: usize) -> usize {
    text.char_indices().nth(scalar).map_or(text.len(), |(byte, _)| byte)
}

impl EngineDocument {
    pub(crate) fn modify_target(&self, at: TextPosition) -> Option<ModifyTarget> {
        let caret = body_paragraph(&self.core, at.paragraph)?;
        let scalar = caret.text.get(..at.byte)?.chars().count();
        let sections = &self.core.document().sections;
        let mut owner = at.paragraph;
        loop {
            let paragraph = body_paragraph(&self.core, owner)?;
            let found: Vec<(usize, usize, ModifyKind)> = paragraph.controls.iter().zip(paragraph.control_text_positions())
                .enumerate()
                .filter_map(|(index, (control, position))| kind_of(control).map(|kind| (index, position, kind)))
                .collect();
            let chosen = if owner == at.paragraph {
                // Right at the caret first (the first one after it), then the nearest before it.
                found.iter().find(|(_, position, _)| *position == scalar)
                    .or_else(|| found.iter().rev().find(|(_, position, _)| *position < scalar))
            } else {
                found.last()
            };
            if let Some(&(control, position, kind)) = chosen {
                let at = TextPosition { paragraph: owner, byte: byte_at(&paragraph.text, position) };
                return Some(ModifyTarget { kind, at, control });
            }
            owner = if owner.paragraph > 0 {
                BodyParagraph { paragraph: owner.paragraph - 1, ..owner }
            } else {
                let section = owner.section.checked_sub(1)?;
                let last = sections.get(section)?.paragraphs.len().checked_sub(1)?;
                BodyParagraph { section, paragraph: last }
            };
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::{new_document, BodyParagraph, DocumentEdit, ModifyKind, NewDocument, TextPosition, TextRange};

    fn body(paragraph: usize) -> BodyParagraph {
        BodyParagraph { section: 0, paragraph }
    }

    fn at(paragraph: usize, byte: usize) -> TextPosition {
        TextPosition { paragraph: body(paragraph), byte }
    }

    #[test]
    fn modify_finds_the_ruby_at_beside_or_before_the_caret_as_hangul_does() {
        let mut document = new_document(NewDocument::default()).unwrap();
        document.apply(DocumentEdit::ReplaceText { range: TextRange { paragraph: body(0), bytes: 0..0 }, replacement: "앞뒤" }).unwrap();
        document.apply(DocumentEdit::InsertRuby { range: TextRange { paragraph: body(0), bytes: 3..3 }, main: "漢字", ruby: "한자", below: false }).unwrap();
        document.apply(DocumentEdit::SplitParagraph { at: at(0, 6) }).unwrap();
        document.apply(DocumentEdit::ReplaceText { range: TextRange { paragraph: body(1), bytes: 0..0 }, replacement: "다음 문단" }).unwrap();
        // Hangul: nothing before the caret at the start of the paragraph.
        assert_eq!(document.modify_target(at(0, 0)), None);
        for caret in [at(0, 3), at(0, 6), at(1, 0), at(1, "다음 문단".len())] {
            let found = document.modify_target(caret).unwrap_or_else(|| panic!("{caret:?}"));
            assert_eq!((found.kind, found.at), (ModifyKind::Ruby, at(0, 3)), "{caret:?}");
        }
    }

    #[test]
    fn modify_takes_the_nearest_control_before_the_caret() {
        let mut document = new_document(NewDocument::default()).unwrap();
        document.apply(DocumentEdit::ReplaceText { range: TextRange { paragraph: body(0), bytes: 0..0 }, replacement: "가나다라" }).unwrap();
        document.apply(DocumentEdit::InsertHyperlink { range: TextRange { paragraph: body(0), bytes: 6..9 }, uri: "https://example.com/" }).unwrap();
        let text = document.paragraph_text(body(0)).unwrap();
        let link = document.modify_target(at(0, text.len())).unwrap();
        assert_eq!(link.kind, ModifyKind::Hyperlink, "{link:?}");
        assert_eq!(document.modify_target(at(0, 3)), None, "the link starts after the caret");
        assert_eq!(document.modify_target(at(0, 0)), None);
        // A table goes before its paragraph's text; a caret later in the document finds it.
        let mut tabled = new_document(NewDocument::default()).unwrap();
        tabled.apply(DocumentEdit::InsertTable { at: at(0, 0), rows: 2, columns: 2 }).unwrap();
        let last = tabled.inner.core.document().sections[0].paragraphs.len() - 1;
        tabled.apply(DocumentEdit::ReplaceText { range: TextRange { paragraph: body(last), bytes: 0..0 }, replacement: "뒤" }).unwrap();
        let found = tabled.modify_target(at(last, "뒤".len())).unwrap();
        assert_eq!(found.kind, ModifyKind::Table, "{found:?}");
    }
}
