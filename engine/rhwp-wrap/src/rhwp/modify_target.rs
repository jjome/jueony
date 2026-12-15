//! 고치기 (Ctrl+N,K, 편집 > 고치기): what Hangul edits from the caret.
//!
//! Hangul 2024's help lists the kinds (그림, 표, 글상자, 그리기 개체, 수식, 글맵시, 머리말·꼬리말,
//! 글자 겹치기, 각주·미주, 덧말, 쪽 번호 위치, 감추기, 필드 입력, 숨은 설명, 색인 표시, 하이퍼링크,
//! 책갈피, 상호 참조, 메일 머지 표시, 계산식): the one right at the caret, or else the first met going
//! back from the caret. A private Hangul (12-14, `ModifyCtrl`) opened 덧말 편집 from right before
//! and right after a 덧말, from later in its paragraph and from the next paragraph, and did
//! nothing, without a message, in a paragraph with no such control before the caret. Fields are
//! different: 하이퍼링크 고치기 and 필드 입력 고치기 opened with the caret right before the field or
//! inside it, and nothing opened from right after it or later in the paragraph. Going back, the
//! first control met decides: with a field met from after it (12-14: a 날짜/시간 코드 or an empty
//! 사용자 정보 field in the paragraph before, or a 책갈피 before the field in the caret's own
//! paragraph) Hangul opened nothing rather than look further back. A 계산식 field in a body
//! paragraph (표를 문자열로 leaves one there) opened nothing at all (12-16): not from right before
//! it, from inside it or from after it, and 계산식 itself works only in a table.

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
            // A field (하이퍼링크, 누름틀 and the others) counts only from right before it or inside
            // it. Met from after it, Hangul stops there and opens nothing.
            let reachable = |index: usize| match paragraph.field_ranges.iter().find(|range| range.control_idx == index) {
                Some(range) if matches!(paragraph.controls.get(index), Some(Control::Field(_))) => {
                    let (start, end) = (range.start_char_idx, range.end_char_idx);
                    owner == at.paragraph && start <= scalar && (scalar < end || start == end)
                }
                _ => true,
            };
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
                // Hangul opens nothing for a 계산식 field outside a table; a cell's 계산식 is
                // opened from its cell (`cell_formula`).
                if !reachable(control) || kind == ModifyKind::Formula {
                    return None;
                }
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
        document.apply(DocumentEdit::InsertRuby { range: TextRange { paragraph: body(0), bytes: 3..3 }, main: "漢字", ruby: "한자", below: false, style: 0 }).unwrap();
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
        document.apply(DocumentEdit::InsertHyperlink { range: TextRange { paragraph: body(0), bytes: 6..12 }, uri: "https://example.com/" }).unwrap();
        let text = document.paragraph_text(body(0)).unwrap();
        // Hangul 2024 (12-14): 하이퍼링크 고치기 opens from right before the link and from inside
        // it, not from after it.
        for caret in [6, 9] {
            let link = document.modify_target(at(0, caret)).unwrap_or_else(|| panic!("{caret}"));
            assert_eq!((link.kind, link.at), (ModifyKind::Hyperlink, at(0, 6)), "{caret}");
        }
        assert_eq!(document.modify_target(at(0, text.len())), None, "after the link");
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

    /// Hangul 2024 (12-14): going back from after a field, the field is the first control met and
    /// nothing opens, even with a 책갈피 before it or from the next paragraph.
    #[test]
    fn modify_stops_at_a_field_met_from_after_it() {
        // Hangul's own file: 책갈피[갈피1] | 참조 [상호 참조] 끝 | 머지 [메일 머지 표시] 끝.
        let hangul = crate::open_document(include_bytes!("../../tests/fixtures/hangul-modify-fields.hwpx")).unwrap();
        let end = |paragraph: usize| hangul.paragraph_text(body(paragraph)).unwrap().len();
        assert_eq!(hangul.modify_target(at(4, 0)).map(|found| found.kind), Some(ModifyKind::Bookmark), "before the reference");
        assert_eq!(hangul.modify_target(at(4, "참조 ".len())).map(|found| found.kind), Some(ModifyKind::CrossReference));
        assert_eq!(hangul.modify_target(at(4, end(4))), None, "after the reference, with the 책갈피 before it");
        assert_eq!(hangul.modify_target(at(5, 0)), None, "the next paragraph");
        // A date code Jueony put in.
        let mut document = new_document(NewDocument::default()).unwrap();
        document.apply(DocumentEdit::ReplaceText { range: TextRange { paragraph: body(0), bytes: 0..0 }, replacement: "x " }).unwrap();
        let date = crate::FieldInput::Date { command: r"\:1년 2월 3일;0;".into(), format: "YYYY년 M월 D일".into(), shown: "2026년 12월 14일".into() };
        let end = document.insert_field_input(at(0, "x ".len()), &date, false).unwrap();
        let field = document.modify_target(at(0, "x ".len())).unwrap();
        assert_eq!((field.kind, field.at), (ModifyKind::FieldInput, at(0, "x ".len())));
        assert_eq!(document.modify_target(at(0, "x 2026".len())).map(|found| found.kind), Some(ModifyKind::FieldInput), "inside");
        assert_eq!(document.modify_target(end), None, "right after the field");
    }

    /// Hangul 2024 (12-16): after 표를 문자열로 the cell's 계산식 field stays in the body paragraph
    /// (`5 7 12.00`), and 고치기 right before it, inside it and after it opened nothing.
    #[test]
    fn modify_opens_nothing_for_a_formula_field_in_the_body() {
        use crate::{CellParagraph, CellTextPosition, CellTextRange, PageLength};
        let mut document = new_document(NewDocument::default()).unwrap();
        let table = document.insert_table_with_width(at(0, 0), 1, 3, PageLength(30000)).unwrap().table;
        let cell = |column: u16| CellParagraph { table, row: 0, column, paragraph: 0 };
        for (column, text) in [(0, "5"), (1, "7"), (2, "합계: 원")] {
            document.replace_cell_text(CellTextRange { paragraph: cell(column), bytes: 0..0 }, text).unwrap();
        }
        document.set_cell_formula(CellTextPosition { paragraph: cell(2), byte: "합계: ".len() }, "=SUM(LEFT)", "%g").unwrap();
        // The cell's paragraph, field and all, as a body paragraph.
        let moved = document.inner.formula_cell_paragraph(cell(2)).map(|(_, paragraph, _)| paragraph.clone()).unwrap();
        assert_eq!(moved.text, "합계: 12원");
        let sections = &mut document.inner.core.document_mut().sections;
        sections[0].paragraphs.push(moved);
        let last = sections[0].paragraphs.len() - 1;
        for caret in ["합계: ".len(), "합계: 1".len(), "합계: 12".len(), "합계: 12원".len()] {
            assert_eq!(document.modify_target(at(last, caret)), None, "{caret}");
        }
        // Before the field there is only the table, further back.
        assert_eq!(document.modify_target(at(last, 0)).map(|found| found.kind), Some(ModifyKind::Table));
    }
}
