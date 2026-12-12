//! 코드 값을 문자로 바꾸기 (Shift+Alt+F10), as Hangul 2024 does it.
//!
//! Hangul reads the hexadecimal digits just before the caret and puts the character with that
//! code in their place: `AC00` becomes 가, `20000` becomes the 한중일 통합 확장 한자-B U+20000.
//! It takes six digits when they spell 100000–10FFFF, else five when they spell 10000 or more,
//! else the last four (or all of fewer). When there are no digits there, or they spell a control
//! character, it goes the other way: the character before the caret becomes its code (가 →
//! `AC00`, U+20000 → `20000`). Measured in Hangul 2024 through its `InputCodeChange` action.

/// What the key writes, and from which byte of the text before the caret.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct CodeSwap {
    pub(crate) start: usize,
    pub(crate) text: String,
}

/// Characters the body keeps as something other than plain text, which the key never writes or
/// turns into a code: controls, the object placeholder and the line and paragraph separators.
fn reserved(character: char) -> bool {
    character.is_control() || matches!(character, '\u{fffc}' | '\u{2028}' | '\u{2029}')
}

/// The swap for the paragraph text `before` the caret, or `None` when the key does nothing.
pub(crate) fn code_swap(before: &str) -> Option<CodeSwap> {
    let digits = before.chars().rev().take_while(char::is_ascii_hexdigit).count();
    let value = |count: usize| u32::from_str_radix(&before[before.len() - count..], 16).ok();
    if digits > 0 {
        let count = if digits >= 6 && value(6).is_some_and(|code| (0x10_0000..=0x10_ffff).contains(&code)) {
            6
        } else if digits >= 5 && value(5).is_some_and(|code| code >= 0x1_0000) {
            5
        } else {
            digits.min(4)
        };
        let code = value(count)?;
        // Hangul writes a lone surrogate for D800–DFFF; a document cannot hold one.
        if (0xd800..=0xdfff).contains(&code) {
            return None;
        }
        if let Some(character) = char::from_u32(code).filter(|character| !reserved(*character)) {
            return Some(CodeSwap { start: before.len() - count, text: character.to_string() });
        }
        if !char::from_u32(code).is_some_and(char::is_control) {
            return None;
        }
    }
    let last = before.chars().next_back().filter(|character| !reserved(*character))?;
    Some(CodeSwap { start: before.len() - last.len_utf8(), text: format!("{:04X}", u32::from(last)) })
}

#[cfg(test)]
mod tests {
    use super::{CodeSwap, code_swap};

    fn swapped(before: &str) -> Option<String> {
        code_swap(before).map(|CodeSwap { start, text }| format!("{}{text}", &before[..start]))
    }

    #[test]
    fn codes_become_characters_like_hangul() {
        // Each pair was read back from Hangul 2024 after its 코드 변환 action.
        for (typed, result) in [
            ("AC00", "가"), ("ac00", "가"), ("0041", "A"), ("41", "A"), ("abc", "\u{0abc}"),
            ("20000", "\u{20000}"), ("2A6DF", "\u{2a6df}"), ("2A6E0", "\u{2a6e0}"), ("30000", "\u{30000}"),
            ("2F800", "\u{2f800}"), ("1F600", "\u{1f600}"), ("x20000", "x\u{20000}"), ("가20000", "가\u{20000}"),
            ("word 20000", "word \u{20000}"), ("U+AC00", "U+가"), ("110000", "1\u{10000}"), ("10FFFF", "\u{10ffff}"),
            ("1234567", "12\u{34567}"), ("12AC00", "1\u{2ac00}"), ("0000AC00", "0000가"), ("00041", "0A"),
            ("000041", "00A"), ("FFFE", "\u{fffe}"), ("FEFF", "\u{feff}"), ("200B", "\u{200b}"),
        ] {
            assert_eq!(swapped(typed).as_deref(), Some(result), "{typed}");
        }
    }

    #[test]
    fn without_a_usable_code_the_last_character_becomes_its_code() {
        for (typed, result) in [
            ("ZZZZ", "ZZZ005A"), ("AC00 ", "AC000020"), ("A", "0041"), ("가", "AC00"), ("\u{20000}", "20000"),
            ("x\u{20000}", "x20000"), ("0", "0030"), ("9", "0039"), ("00000", "00000030"), ("000D", "0000044"),
            ("0009", "0000039"), ("AC00가", "AC00AC00"), ("g", "0067"), ("가 나", "가 B098"),
        ] {
            assert_eq!(swapped(typed).as_deref(), Some(result), "{typed}");
        }
    }

    #[test]
    fn nothing_happens_without_text_or_for_codes_a_document_cannot_hold() {
        assert_eq!(code_swap(""), None);
        // Hangul writes a lone surrogate here; Jueony leaves the digits.
        assert_eq!(code_swap("D800"), None);
        assert_eq!(code_swap("DC00"), None);
        // An object placeholder or a tab before the caret stays as it is.
        assert_eq!(code_swap("가\u{fffc}"), None);
        assert_eq!(code_swap("가\t"), None);
        // A code for a separator or the object placeholder is not written.
        assert_eq!(code_swap("2028"), None);
        assert_eq!(code_swap("FFFC"), None);
    }
}
