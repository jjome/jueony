use std::fmt::Write;

use jueony_editor_native::document_compare::{ComparedParagraph, DocumentComparison, ParagraphChangeKind};

const MAX_DISPLAY_BYTES: usize = 120 * 1024;

/// Builds bounded read-only comparison columns for the same ordered set of changes.
pub(crate) fn comparison_text(comparison: &DocumentComparison) -> (String, String) {
    let mut before = String::new();
    let mut after = String::new();
    let changes: Vec<_> = comparison.hunks().iter().filter(|change| change.kind != ParagraphChangeKind::Equal).collect();
    for (index, change) in changes.iter().enumerate() {
        let index = index + 1;
        let label = match change.kind {
            ParagraphChangeKind::Insert => "추가",
            ParagraphChangeKind::Delete => "삭제",
            ParagraphChangeKind::Replace => "변경",
            ParagraphChangeKind::Equal => continue,
        };
        let left = change_text(index, label, &comparison.before_paragraphs()[change.before.clone()]);
        let right = change_text(index, label, &comparison.after_paragraphs()[change.after.clone()]);
        if left.len() > MAX_DISPLAY_BYTES - before.len() || right.len() > MAX_DISPLAY_BYTES - after.len() {
            let omitted = format!("\n\n{index}–{}번 변경은 표시 한도를 넘었습니다.", changes.len());
            before.push_str(&omitted);
            after.push_str(&omitted);
            break;
        }
        before.push_str(&left);
        after.push_str(&right);
    }
    if changes.is_empty() {
        let equal = "비교한 일반 본문에 변경이 없습니다.";
        before.push_str(equal);
        after.push_str(equal);
    }
    (before, after)
}

fn change_text(index: usize, label: &str, paragraphs: &[ComparedParagraph]) -> String {
    let mut display = format!("{index}. {label}\n");
    if paragraphs.is_empty() {
        display.push_str("해당 문단 없음\n");
    }
    for paragraph in paragraphs {
        let at = paragraph.address;
        let _ = writeln!(display, "{}구역 {}문단", at.section + 1, at.index + 1);
        for character in paragraph.text.chars() {
            match character {
                '\n' | '\r' | '\t' => display.push(character),
                character if character.is_control() => {
                    let _ = write!(display, "[U+{:04X}]", character as u32);
                }
                _ => display.push(character),
            }
        }
        display.push('\n');
    }
    display.push('\n');
    display
}

#[cfg(test)]
mod tests {
    use super::*;
    use jueony_editor_native::{DocumentFormat, Paragraph, ReplaceText, TextRange, open};

    #[test]
    fn shows_only_changed_paragraphs_and_preserves_each_sources_words_and_address() {
        let mut before = open();
        let mut after = open();
        let at = Paragraph { section: 0, index: 0 };
        let blank = before.create_document().unwrap();
        let original = before.replace_text(ReplaceText {
            version: blank, range: TextRange { paragraph: at, bytes: 0..0 }, replacement: "이전 결재 📝",
        }).unwrap();
        let left = before.encode_document(original, DocumentFormat::Hwp).unwrap();
        let left = before.open_document(&left).unwrap();
        let blank = after.create_document().unwrap();
        let revised = after.replace_text(ReplaceText {
            version: blank, range: TextRange { paragraph: at, bytes: 0..0 }, replacement: "새 결재 📝",
        }).unwrap();
        let right = after.encode_document(revised, DocumentFormat::Hwpx).unwrap();
        let right = after.open_document(&right).unwrap();
        let result = jueony_editor_native::document_compare::compare_documents(&before, left, &after, right).unwrap();
        let (left, right) = comparison_text(&result);
        assert!(left.contains("1구역 1문단\n이전 결재 📝"));
        assert!(right.contains("1구역 1문단\n새 결재 📝"));
        assert!(!left.contains("새 결재"));
        assert!(!right.contains("이전 결재"));
    }
}
