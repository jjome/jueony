//! 글머리표 및 문단 번호 창의 문단 번호 칸: 문서의 문단 번호 정의를 1–3수준 견본 글자로 보인다.

use ::rhwp::model::style::{Numbering, NumberingHead};

use super::EngineDocument;

/// HWP 번호 형식 코드(표 43)의 첫 번호.
fn first_number(format: u8) -> &'static str {
    match format {
        1 => "①",
        2 => "I",
        3 => "i",
        4 => "A",
        5 => "a",
        6 => "Ⓐ",
        7 => "ⓐ",
        8 => "가",
        9 => "㉮",
        10 => "ㄱ",
        11 => "㉠",
        12 => "일",
        13 => "一",
        14 => "㊀",
        _ => "1",
    }
}

/// 한 수준의 형식 문자열에서 `^n`을 n수준의 첫 번호로 바꾼다.
fn render_level(format: &str, heads: &[NumberingHead; 7]) -> String {
    let mut out = String::new();
    let mut chars = format.chars().peekable();
    while let Some(ch) = chars.next() {
        let level = chars.peek().and_then(|next| next.to_digit(10)).filter(|level| (1..=7).contains(level));
        match (ch, level) {
            ('^', Some(level)) => {
                chars.next();
                out.push_str(first_number(heads[level as usize - 1].number_format));
            }
            _ => out.push(ch),
        }
    }
    out
}

pub(super) fn numbering_preview(definition: &Numbering) -> String {
    definition.level_formats.iter().take(3)
        .map(|format| render_level(format, &definition.heads))
        .filter(|level| !level.trim().is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

impl EngineDocument {
    /// 정의 번호(1부터)와 견본 글자.
    pub(crate) fn paragraph_numbering_previews(&self) -> Vec<(u16, String)> {
        self.core.document().doc_info.numberings.iter().enumerate()
            .filter_map(|(index, definition)| Some((u16::try_from(index + 1).ok()?, numbering_preview(definition))))
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{new_document, open_document, BasicNumbering, BasicNumberingPattern, BodyParagraph, DocumentFormat, NewDocument};

    #[test]
    fn previews_name_each_level_with_its_first_number() {
        let mut definition = Numbering { level_formats: std::array::from_fn(|index| format!("^{}.", index + 1)), ..Numbering::default() };
        definition.heads[1].number_format = 8;
        definition.level_formats[2] = "(^3)".into();
        definition.heads[2].number_format = 1;
        assert_eq!(numbering_preview(&definition), "1. 가. (①)");
        definition.level_formats[1] = "^1.^2".into();
        assert_eq!(numbering_preview(&definition), "1. 1.가 (①)");
    }

    #[test]
    fn a_created_basic_numbering_is_listed_after_saving() {
        let mut document = new_document(NewDocument::default()).unwrap();
        document.inner.core.insert_text_native(0, 0, 0, "가").unwrap();
        let before = document.paragraph_numbering_previews().len();
        let plan = BasicNumbering { pattern: BasicNumberingPattern::Parenthesized, level: 0, start: 1 };
        let id = document.create_basic_numbering(BodyParagraph { section: 0, paragraph: 0 }, plan).unwrap();
        for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            let reopened = open_document(&document.encode(format).unwrap()).unwrap();
            let previews = reopened.paragraph_numbering_previews();
            assert_eq!(previews.len(), before + 1, "{format:?}");
            assert_eq!(previews.iter().find(|(known, _)| *known == id).map(|(_, text)| text.as_str()), Some("(1) (1) (1)"), "{format:?}");
        }
    }
}
