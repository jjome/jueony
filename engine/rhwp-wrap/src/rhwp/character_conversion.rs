//! 글자 바꾸기 (대문자/소문자, 전각/반각, 일어): changes the selected characters one for one,
//! keeping every character's shape. The tables follow what Hangul 2024 does, measured through its
//! `ConvertCase`, `ConvertFullHalfWidth` and `ConvertHiraGata` actions (see the fixture test).

use super::*;
use crate::CharacterConversion;

/// 전각/반각 바꾸기's 바꿀 대상 bits, in Hangul's parameter order.
pub const WIDTH_NUMBERS: u8 = 1;
/// 영문자: Hangul's set also takes the ASCII symbols and the space with the letters.
pub const WIDTH_LETTERS: u8 = 2;
pub const WIDTH_SYMBOLS: u8 = 4;
pub const WIDTH_KATAKANA: u8 = 8;
pub const WIDTH_JAMO: u8 = 16;

/// Code points whose case Hangul changes (its table is Unicode 5.1's simple case pairs in these
/// blocks; Latin-1 letters, circled letters and later additions stay as they are).
fn case_source(code: u32) -> bool {
    matches!(code,
        0x41..=0x5A | 0x61..=0x7A | 0x100..=0x23E | 0x241..=0x24F | 0x250..=0x2AF | 0x370..=0x37E | 0x384..=0x3F2
        | 0x3F4..=0x3FF | 0x400..=0x523 | 0x531..=0x556 | 0x561..=0x586 | 0x10A0..=0x10C5 | 0x1D79 | 0x1D7D
        | 0x1E00..=0x1FFF | 0x2132 | 0x214E | 0x2160..=0x217F | 0x2183 | 0x2184 | 0x2C00..=0x2C2E | 0x2C30..=0x2C5E
        | 0x2C60..=0x2C6F | 0x2C72..=0x2C76 | 0x2C80..=0x2CE3 | 0x2D00..=0x2D25 | 0xA640..=0xA65F | 0xA662..=0xA66D
        | 0xA680..=0xA697 | 0xA722..=0xA72F | 0xA732..=0xA76F | 0xA779..=0xA787 | 0xA78B | 0xA78C
        | 0xFF21..=0xFF3A | 0xFF41..=0xFF5A)
        // Letters whose other case came after Unicode 5.1.
        && !matches!(code, 0x19B | 0x252 | 0x25C | 0x264 | 0x26C | 0x261 | 0x265 | 0x266 | 0x26A | 0x282 | 0x287 | 0x29D | 0x29E)
}

fn single(mut chars: impl Iterator<Item = char>) -> Option<char> {
    let first = chars.next()?;
    chars.next().is_none().then_some(first)
}

fn simple_upper(ch: char) -> Option<char> {
    // Greek with ypogegrammeni: the simple mapping is the titlecase letter.
    let code = ch as u32;
    let titled = match code {
        0x1F80..=0x1F87 | 0x1F90..=0x1F97 | 0x1FA0..=0x1FA7 => Some(code + 8),
        0x1FB3 | 0x1FC3 | 0x1FF3 => Some(code + 9),
        _ => None,
    };
    titled.and_then(char::from_u32).or_else(|| single(ch.to_uppercase()))
}

fn simple_lower(ch: char) -> Option<char> {
    single(ch.to_lowercase())
}

/// 모두 대문자로 for one character; only pairs that map back (so not ı, ſ, ς or Dž).
pub(crate) fn upper(ch: char) -> char {
    if !case_source(ch as u32) {
        return ch;
    }
    simple_upper(ch).filter(|&up| up != ch && simple_lower(up) == Some(ch)).unwrap_or(ch)
}

/// 모두 소문자로 for one character.
pub(crate) fn lower(ch: char) -> char {
    if !case_source(ch as u32) {
        return ch;
    }
    simple_lower(ch).filter(|&low| low != ch && simple_upper(low) == Some(ch)).unwrap_or(ch)
}

const SENTENCE_ENDS: [char; 3] = ['.', '!', '?'];

/// 대문자/소문자 바꾸기 over the selected part of one paragraph. Hangul treats the start of the
/// selection like the start of a word and of a sentence; a word starts after any non-letter
/// (digits and punctuation included), a sentence after `.`, `!` or `?` and a space or tab.
pub(crate) fn convert_case(chars: &[char], kind: u8) -> Vec<char> {
    let mut out = Vec::with_capacity(chars.len());
    let mut sentence = true;
    for (index, &ch) in chars.iter().enumerate() {
        let previous = index.checked_sub(1).map(|at| chars[at]);
        let word = previous.is_none_or(|prev| !prev.is_alphabetic());
        if previous.is_some_and(|prev| SENTENCE_ENDS.contains(&prev)) && ch.is_whitespace() {
            sentence = true;
        }
        let sentence_start = sentence && !ch.is_whitespace();
        if sentence_start {
            sentence = false;
        }
        out.push(match kind {
            0 => upper(ch),
            1 => lower(ch),
            2 if upper(ch) != ch => upper(ch),
            // Hangul swaps small roman numerals up but leaves the capitals.
            2 if (0x2160..=0x216F).contains(&(ch as u32)) => ch,
            2 => lower(ch),
            3 if word => upper(ch),
            3 => lower(ch),
            4 if sentence_start => upper(ch),
            5 if sentence_start => upper(ch),
            5 => lower(ch),
            _ => ch,
        });
    }
    out
}

/// One character by 전각/반각 바꾸기's 바꿀 대상, with Hangul's one-way pairs (ｰ and ･ only
/// widen; ← only narrows from its half form).
fn width_pair(ch: char, to_full: bool, targets: u8) -> Option<char> {
    let code = ch as u32;
    let mapped = if to_full {
        match code {
            0x30..=0x39 if targets & WIDTH_NUMBERS != 0 => code + 0xFEE0,
            0x20 if targets & WIDTH_LETTERS != 0 => 0x3000,
            0x21..=0x7E if targets & WIDTH_LETTERS != 0 && !(0x30..=0x39).contains(&code) => code + 0xFEE0,
            0xFF65..=0xFF9F if targets & WIDTH_KATAKANA != 0 => u32::from(HALF_KATAKANA[(code - 0xFF65) as usize]),
            0xFFA0..=0xFFDC if targets & WIDTH_JAMO != 0 => half_jamo_compat(code)?,
            _ if targets & WIDTH_SYMBOLS != 0 => match code {
                0xA2 => 0xFFE0, 0xA3 => 0xFFE1, 0xA5 => 0xFFE5, 0xA6 => 0xFFE4, 0xAC => 0xFFE2, 0xAF => 0xFFE3,
                0x20A9 => 0xFFE6, 0xFF61 => 0x3002, 0xFF62 => 0x300C, 0xFF63 => 0x300D, 0xFF64 => 0x3001,
                0xFFE8 => 0x2502, 0xFFE9..=0xFFEC => code - 0xFFE9 + 0x2190, 0xFFED => 0x25A0, 0xFFEE => 0x25CB,
                _ => return None,
            },
            _ => return None,
        }
    } else {
        match code {
            0xFF10..=0xFF19 if targets & WIDTH_NUMBERS != 0 => code - 0xFEE0,
            0x3000 if targets & WIDTH_LETTERS != 0 => 0x20,
            0xFF01..=0xFF5E if targets & WIDTH_LETTERS != 0 && !(0xFF10..=0xFF19).contains(&code) => code - 0xFEE0,
            0x30A1..=0x30F3 if targets & WIDTH_KATAKANA != 0 => {
                // Voiced kana stay: Hangul only narrows the plain letters (・ and ー are outside).
                let at = HALF_KATAKANA.iter().position(|&full| u32::from(full) == code)?;
                0xFF65 + at as u32
            }
            0x3131..=0x3164 if targets & WIDTH_JAMO != 0 => (0xFFA0..=0xFFDC).find(|&half| half_jamo_compat(half) == Some(code))?,
            _ if targets & WIDTH_SYMBOLS != 0 => match code {
                0x2191..=0x2193 => code - 0x2190 + 0xFFE9, 0x2502 => 0xFFE8, 0x25A0 => 0xFFED, 0x25CB => 0xFFEE,
                0x3001 => 0xFF64, 0x3002 => 0xFF61, 0x300C => 0xFF62, 0x300D => 0xFF63, 0xFFE6 => 0x20A9,
                _ => return None,
            },
            _ => return None,
        }
    };
    char::from_u32(mapped).filter(|&out| out != ch)
}

/// U+FF65..U+FF9F as full-width characters (・ ヲ small kana ー アイウエオ … ン and the two marks).
const HALF_KATAKANA: [u16; 59] = [
    0x30FB, 0x30F2, 0x30A1, 0x30A3, 0x30A5, 0x30A7, 0x30A9, 0x30E3, 0x30E5, 0x30E7, 0x30C3, 0x30FC, 0x30A2, 0x30A4,
    0x30A6, 0x30A8, 0x30AA, 0x30AB, 0x30AD, 0x30AF, 0x30B1, 0x30B3, 0x30B5, 0x30B7, 0x30B9, 0x30BB, 0x30BD, 0x30BF,
    0x30C1, 0x30C4, 0x30C6, 0x30C8, 0x30CA, 0x30CB, 0x30CC, 0x30CD, 0x30CE, 0x30CF, 0x30D2, 0x30D5, 0x30D8, 0x30DB,
    0x30DE, 0x30DF, 0x30E0, 0x30E1, 0x30E2, 0x30E4, 0x30E6, 0x30E8, 0x30E9, 0x30EA, 0x30EB, 0x30EC, 0x30ED, 0x30EF,
    0x30F3, 0x3099, 0x309A,
];

/// The compatibility jamo (U+3131..U+3164) for a half-width one (U+FFA0..U+FFDC): ㄱ..ㅎ are U+3131..U+314E, the vowels skip the unused half-width slots.
fn half_jamo_compat(half: u32) -> Option<u32> {
    let compat = match half {
        0xFFA0 => 0x3164,
        0xFFA1..=0xFFBE => half - 0xFFA1 + 0x3131,
        0xFFC2..=0xFFC7 => half - 0xFFC2 + 0x314F,
        0xFFCA..=0xFFCF => half - 0xFFCA + 0x3155,
        0xFFD2..=0xFFD7 => half - 0xFFD2 + 0x315B,
        0xFFDA..=0xFFDC => half - 0xFFDA + 0x3161,
        _ => return None,
    };
    Some(compat)
}

/// 전각/반각 바꾸기 for one character.
pub(crate) fn convert_width(ch: char, to_full: bool, targets: u8) -> char {
    width_pair(ch, to_full, targets).unwrap_or(ch)
}

/// 일어 바꾸기 for one character: hiragana to katakana or back (ゔ ゝ ゞ included; ヵ ヶ stay).
pub(crate) fn convert_kana(ch: char, to_katakana: bool) -> char {
    let code = ch as u32;
    let mapped = match (to_katakana, code) {
        (true, 0x3041..=0x3094 | 0x309D | 0x309E) => code + 0x60,
        (false, 0x30A1..=0x30F4 | 0x30FD | 0x30FE) => code - 0x60,
        _ => return ch,
    };
    char::from_u32(mapped).unwrap_or(ch)
}

/// The selected characters of one paragraph after `conversion`; the same count, one for one.
pub fn convert_characters(chars: &[char], conversion: CharacterConversion) -> Vec<char> {
    match conversion {
        CharacterConversion::Case(kind) => convert_case(chars, kind),
        CharacterConversion::Width { full, targets } => chars.iter().map(|&ch| convert_width(ch, full, targets)).collect(),
        CharacterConversion::Kana { katakana } => chars.iter().map(|&ch| convert_kana(ch, katakana)).collect(),
    }
}

impl EngineDocument {
    /// 글자 바꾸기 between `start` and `end` in one section's body. Each character keeps its
    /// shape; controls and fields stay where they are since the text keeps its length.
    pub(super) fn convert_characters(
        &mut self, start: TextPosition, end: TextPosition, conversion: CharacterConversion,
    ) -> Result<AppliedEdit, EditDocumentError> {
        let section = start.paragraph.section;
        if end.paragraph.section != section
            || (start.paragraph.paragraph, start.byte) >= (end.paragraph.paragraph, end.byte)
        {
            return Err(EditDocumentError::InvalidRange);
        }
        let mut targets = Vec::new();
        for index in start.paragraph.paragraph..=end.paragraph.paragraph {
            let target = BodyParagraph { section, paragraph: index };
            let paragraph = body_paragraph(&self.core, target).ok_or(EditDocumentError::ParagraphNotFound)?;
            let from = if target == start.paragraph { start.byte } else { 0 };
            let to = if target == end.paragraph { end.byte } else { paragraph.text.len() };
            let (Some(before), Some(selected)) = (paragraph.text.get(..from), paragraph.text.get(from..to)) else {
                return Err(EditDocumentError::InvalidRange);
            };
            let old: Vec<char> = selected.chars().collect();
            let new = convert_characters(&old, conversion);
            if new == old {
                continue;
            }
            let shapes = preservation::character_shapes(paragraph).ok_or(EditDocumentError::UnsupportedContent)?;
            if new.iter().zip(&old).any(|(a, b)| a.len_utf16() != b.len_utf16()) {
                return Err(EditDocumentError::UnsupportedContent);
            }
            let offset = before.chars().count();
            let mut text = before.to_owned();
            text.extend(new.iter());
            text.push_str(&paragraph.text[to..]);
            // The text keeps its UTF-16 length, so every shape run keeps its start. Setting the
            // first changed character's own shape again lays the paragraph out with the new text.
            let first = offset + new.iter().zip(&old).position(|(a, b)| a != b).unwrap_or(0);
            targets.push((target, text, first, shapes));
        }
        let Some(first) = targets.first().map(|(target, ..)| *target) else {
            return Ok(AppliedEdit { changed: false, affected_from: start.paragraph, insertion_end: None });
        };
        self.atomic_edit(|core| {
            core.begin_batch_native().map_err(|_| EditDocumentError::EditFailed)?;
            let update = (|| {
                for (target, text, first, shapes) in &targets {
                    let paragraph = core.document_mut().sections.get_mut(target.section)
                        .and_then(|section| section.paragraphs.get_mut(target.paragraph))
                        .ok_or(EditDocumentError::EditFailed)?;
                    paragraph.text.clone_from(text);
                    core.set_char_shape_id_native(target.section, target.paragraph, *first, *first + 1, shapes[*first])
                        .map_err(|_| EditDocumentError::EditFailed)?;
                }
                Ok(())
            })();
            let end = core.end_batch_native().map_err(|_| EditDocumentError::EditFailed);
            update.and(end.map(|_| ()))?;
            for (target, text, _, shapes) in &targets {
                let actual = body_paragraph(core, *target).ok_or(EditDocumentError::EditFailed)?;
                if actual.text != *text || preservation::character_shapes(actual).as_ref() != Some(shapes) {
                    return Err(EditDocumentError::EditFailed);
                }
            }
            Ok(())
        })?;
        Ok(AppliedEdit { changed: true, affected_from: first, insertion_end: None })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{open_document, DocumentEdit, DocumentFormat};

    const SOURCE: &[u8] = include_bytes!("../../../../apps/editor-native/tests/fixtures/char-convert-source.hwpx");
    const HANGUL_HWPX: &[u8] = include_bytes!("../../../../apps/editor-native/tests/fixtures/char-convert-hangul.hwpx");
    const HANGUL_HWP: &[u8] = include_bytes!("../../../../apps/editor-native/tests/fixtures/char-convert-hangul.hwp");

    /// What Hangul 2024 did to paragraphs 1..=25 of the fixture (each the whole paragraph).
    fn plan() -> Vec<CharacterConversion> {
        use CharacterConversion::{Case, Kana, Width};
        let mut plan: Vec<CharacterConversion> = (0..6).map(Case).collect();
        plan.extend([Case(0), Case(1), Case(2)]);
        for full in [false, true] {
            plan.extend([1, 2, 4, 8, 16, 31, 7].map(|targets| Width { full, targets }));
        }
        plan.extend([Kana { katakana: true }, Kana { katakana: false }]);
        plan
    }

    fn texts_and_shapes(document: &crate::Document, count: usize) -> Vec<(String, Vec<u32>)> {
        (1..=count).map(|index| {
            let paragraph = body_paragraph(&document.inner.core, BodyParagraph { section: 0, paragraph: index }).unwrap();
            (paragraph.text.clone(), preservation::character_shapes(paragraph).unwrap())
        }).collect()
    }

    #[test]
    fn each_conversion_matches_what_hangul_saved() {
        let plan = plan();
        let mut document = open_document(SOURCE).unwrap();
        for (index, &conversion) in plan.iter().enumerate() {
            let paragraph = BodyParagraph { section: 0, paragraph: index + 1 };
            let end = document.paragraph_text(paragraph).unwrap().len();
            let applied = document.apply(DocumentEdit::ConvertCharacters {
                start: TextPosition { paragraph, byte: 0 }, end: TextPosition { paragraph, byte: end }, conversion,
            }).unwrap();
            assert!(applied.changed, "paragraph {} {conversion:?}", index + 1);
        }
        let ours = texts_and_shapes(&document, plan.len());
        let sources = texts_and_shapes(&open_document(SOURCE).unwrap(), plan.len());
        let mut failures = Vec::new();
        for (name, bytes) in [("HWPX", HANGUL_HWPX), ("HWP", HANGUL_HWP)] {
            let hangul = texts_and_shapes(&open_document(bytes).unwrap(), plan.len());
            for (index, (((text, shapes), (want_text, want_shapes)), (source, _))) in ours.iter().zip(&hangul).zip(&sources).enumerate() {
                let differences: Vec<String> = text.chars().zip(want_text.chars()).zip(source.chars())
                    .filter(|((a, b), _)| a != b)
                    .map(|((a, b), from)| format!("{:04X}>{:04X} (Hangul {:04X})", from as u32, a as u32, b as u32))
                    .take(40).collect();
                if !differences.is_empty() || text.chars().count() != want_text.chars().count() {
                    failures.push(format!("{name} paragraph {} {:?}: {}", index + 1, plan[index], differences.join(" ")));
                }
                if shapes != want_shapes {
                    failures.push(format!("{name} paragraph {} shapes", index + 1));
                }
            }
        }
        assert!(failures.is_empty(), "{}", failures.join("\n"));
        // The converted document saves and opens with the same text in both formats.
        for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            let reopened = open_document(&document.encode(format).unwrap()).unwrap();
            assert_eq!(texts_and_shapes(&reopened, plan.len()), ours, "{format:?}");
        }
    }

    #[test]
    fn a_selection_starts_a_word_and_a_sentence() {
        // Measured in Hangul on "hello wORLD. next one": (start, length, kind) -> result.
        let line: Vec<char> = "hello wORLD. next one".chars().collect();
        for (from, len, kind, want) in [
            (6, 9, 0, "hello WORLD. NExt one"), (6, 9, 2, "hello World. NExt one"), (6, 9, 3, "hello World. Next one"),
            (6, 9, 4, "hello WORLD. Next one"), (6, 9, 5, "hello World. Next one"),
            (2, 7, 3, "heLlo WorLD. next one"), (2, 7, 4, "heLlo wORLD. next one"), (2, 7, 5, "heLlo worLD. next one"),
            (14, 7, 3, "hello wORLD. nExt One"), (14, 7, 4, "hello wORLD. nExt one"),
            (8, 3, 2, "hello wOrld. next one"), (8, 3, 3, "hello wORld. next one"), (8, 3, 4, "hello wORLD. next one"),
        ] {
            let mut out = line.clone();
            out.splice(from..from + len, convert_case(&line[from..from + len], kind));
            assert_eq!(out.iter().collect::<String>(), want, "{from} {len} {kind}");
        }
    }

    #[test]
    fn a_partial_selection_keeps_shapes_and_converts_only_its_characters() {
        let mut document = crate::new_document(crate::NewDocument::default()).unwrap();
        let first = BodyParagraph { section: 0, paragraph: 0 };
        document.apply(DocumentEdit::ReplaceText { range: crate::TextRange { paragraph: first, bytes: 0..0 }, replacement: "hello wORLD. next one" }).unwrap();
        document.apply(DocumentEdit::SplitParagraph { at: TextPosition { paragraph: first, byte: 21 } }).unwrap();
        let second = BodyParagraph { section: 0, paragraph: 1 };
        document.apply(DocumentEdit::ReplaceText { range: crate::TextRange { paragraph: second, bytes: 0..0 }, replacement: "more words here" }).unwrap();
        // Hangul: from "xt one" to "more " with 단어 첫 글자만 대문자로 gives "neXt One | More words here".
        document.apply(DocumentEdit::ConvertCharacters {
            start: TextPosition { paragraph: first, byte: 15 }, end: TextPosition { paragraph: second, byte: 5 },
            conversion: CharacterConversion::Case(3),
        }).unwrap();
        assert_eq!(document.paragraph_text(first).unwrap(), "hello wORLD. neXt One");
        assert_eq!(document.paragraph_text(second).unwrap(), "More words here");
        let unchanged = document.apply(DocumentEdit::ConvertCharacters {
            start: TextPosition { paragraph: first, byte: 0 }, end: TextPosition { paragraph: first, byte: 5 },
            conversion: CharacterConversion::Kana { katakana: true },
        }).unwrap();
        assert!(!unchanged.changed);
        assert!(document.apply(DocumentEdit::ConvertCharacters {
            start: TextPosition { paragraph: second, byte: 3 }, end: TextPosition { paragraph: first, byte: 0 },
            conversion: CharacterConversion::Case(0),
        }).is_err());
    }

    #[test]
    fn hangul_leaves_a_few_pairs_jueony_does_not_copy() {
        // Hangul turns ‘ ’ “ ” into U+A850..A853 and 『 』 into U+A854/A855 (Phags-pa letters) and
        // ゠ into the unassigned U+3040; Jueony leaves them.
        for ch in ['\u{2018}', '\u{2019}', '\u{201C}', '\u{201D}'] {
            assert_eq!(convert_width(ch, true, 31), ch);
        }
        for ch in ['\u{300E}', '\u{300F}'] {
            assert_eq!(convert_width(ch, false, 31), ch);
        }
        assert_eq!(convert_kana('\u{30A0}', false), '\u{30A0}');
    }
}
