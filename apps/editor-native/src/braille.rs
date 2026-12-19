//! 점자로 바꾸기: Korean braille as 한국 점자 규정 (2020) writes it, in Unicode braille patterns:
//! Hangul with its 약자 and 약어, numbers, uncontracted Latin letters and punctuation; then the
//! lines and pages of a braille sheet, as Unicode text or braille ASCII (.brf).

use jueony_editor_native::document_reading::{ReadingBlock, ReadingContent, ReadingInline};

/// An empty cell.
const BLANK: char = '\u{2800}';
const NUMBER: &str = "⠼";
const CAPITAL: &str = "⠠";
const CAPITAL_END: &str = "⠠⠄";
const ROMAN: &str = "⠴";
const ROMAN_END: &str = "⠲";
/// 구분표 between a vowel and 예 or 애.
const SEPARATOR: &str = "⠤";
/// 온표 before a letter standing alone; also what a sign without braille becomes.
const WHOLE: &str = "⠿";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct BrailleSettings {
    pub(crate) cells: usize,
    pub(crate) lines: usize,
    pub(crate) page_numbers: bool,
    /// 약자와 약어를 쓴다; otherwise every syllable is spelled out (정자).
    pub(crate) contracted: bool,
}

impl Default for BrailleSettings {
    fn default() -> Self {
        Self { cells: 32, lines: 26, page_numbers: true, contracted: true }
    }
}

impl BrailleSettings {
    pub(crate) const CELLS: std::ops::RangeInclusive<usize> = 10..=100;
    pub(crate) const LINES: std::ops::RangeInclusive<usize> = 4..=100;
}

/// A word as pieces a line may end between (one syllable, number or letter run each).
pub(crate) type Word = Vec<String>;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct BrailleParagraph {
    pub(crate) words: Vec<Word>,
    /// A heading: a blank line goes before it.
    pub(crate) heading: bool,
}

#[rustfmt::skip]
const INITIALS: [&str; 19] = ["⠈", "⠠⠈", "⠉", "⠊", "⠠⠊", "⠐", "⠑", "⠘", "⠠⠘", "⠠", "⠠⠠", "", "⠨", "⠠⠨", "⠰", "⠋", "⠓", "⠙", "⠚"];
#[rustfmt::skip]
const VOWELS: [&str; 21] = ["⠣", "⠗", "⠜", "⠜⠗", "⠎", "⠝", "⠱", "⠌", "⠥", "⠧", "⠧⠗", "⠽", "⠬", "⠍", "⠏", "⠏⠗", "⠍⠗", "⠩", "⠪", "⠺", "⠕"];
#[rustfmt::skip]
const FINALS: [&str; 28] = ["", "⠁", "⠁⠁", "⠁⠄", "⠒", "⠒⠅", "⠒⠴", "⠔", "⠂", "⠂⠁", "⠂⠢", "⠂⠃", "⠂⠄", "⠂⠦", "⠂⠲", "⠂⠴", "⠢", "⠃", "⠃⠄", "⠄", "⠌", "⠶", "⠅", "⠆", "⠖", "⠦", "⠲", "⠴"];
#[rustfmt::skip]
const LETTERS: [&str; 26] = ["⠁", "⠃", "⠉", "⠙", "⠑", "⠋", "⠛", "⠓", "⠊", "⠚", "⠅", "⠇", "⠍", "⠝", "⠕", "⠏", "⠟", "⠗", "⠎", "⠞", "⠥", "⠧", "⠺", "⠭", "⠽", "⠵"];
/// 약어: only at the start of a word.
const PHRASES: [(&str, &str); 7] =
    [("그래서", "⠁⠎"), ("그러나", "⠁⠉"), ("그러면", "⠁⠒"), ("그러므로", "⠁⠢"), ("그런데", "⠁⠝"), ("그리고", "⠁⠥"), ("그리하여", "⠁⠱")];

/// Indexes into the jamo tables that the rules name.
mod jamo {
    pub(super) const GIYEOK: usize = 0;
    pub(super) const SSANG_GIYEOK: usize = 1;
    pub(super) const SIOT: usize = 9;
    pub(super) const SSANG_SIOT: usize = 10;
    pub(super) const IEUNG: usize = 11;
    pub(super) const PIEUP: usize = 17;
    pub(super) const A: usize = 0;
    pub(super) const AE: usize = 1;
    pub(super) const EO: usize = 4;
    pub(super) const YEO: usize = 6;
    pub(super) const YE: usize = 7;
    pub(super) const O: usize = 8;
    pub(super) const U: usize = 13;
    pub(super) const EU: usize = 18;
    pub(super) const I: usize = 20;
    pub(super) const FINAL_SIOT: usize = 19;
    pub(super) const FINAL_SSANG_SIOT: usize = 20;
    pub(super) const FINAL_IEUNG: usize = 21;
}

/// The initial, vowel and final of a precomposed syllable.
fn split(letter: char) -> Option<(usize, usize, usize)> {
    let index = u32::from(letter).checked_sub(0xAC00).filter(|index| *index < 11_172)? as usize;
    Some((index / 588, index % 588 / 28, index % 28))
}

/// The 약자 of vowel `vowel` with the first part of final `last`, and the rest of the final.
fn rime(initial: usize, vowel: usize, last: usize) -> Option<(&'static str, &'static str)> {
    use jamo::{EO, EU, FINAL_IEUNG, I, O, U, YEO};
    // ㅅ, ㅆ, ㅈ, ㅉ, ㅊ before 영's sign read as 성, 썽, 정, 쩡, 청.
    let hissing = matches!(initial, 9 | 10 | 12 | 13 | 14);
    let (group, rest) = match last {
        1 => ('ㄱ', ""),
        2 => ('ㄱ', "⠁"),
        3 => ('ㄱ', "⠄"),
        4 => ('ㄴ', ""),
        5 => ('ㄴ', "⠅"),
        6 => ('ㄴ', "⠴"),
        8 => ('ㄹ', ""),
        9 => ('ㄹ', "⠁"),
        10 => ('ㄹ', "⠢"),
        11 => ('ㄹ', "⠃"),
        12 => ('ㄹ', "⠄"),
        13 => ('ㄹ', "⠦"),
        14 => ('ㄹ', "⠲"),
        15 => ('ㄹ', "⠴"),
        FINAL_IEUNG => ('ㅇ', ""),
        _ => return None,
    };
    let sign = match (vowel, group) {
        (EO, 'ㄱ') => "⠹",
        (EO, 'ㄴ') => "⠾",
        (EO, 'ㄹ') => "⠞",
        (EO, 'ㅇ') if hissing => "⠻",
        (YEO, 'ㄴ') => "⠡",
        (YEO, 'ㄹ') => "⠳",
        (YEO, 'ㅇ') if !hissing => "⠻",
        (O, 'ㄱ') => "⠭",
        (O, 'ㄴ') => "⠷",
        (O, 'ㅇ') => "⠿",
        (U, 'ㄴ') => "⠛",
        (U, 'ㄹ') => "⠯",
        (EU, 'ㄴ') => "⠵",
        (EU, 'ㄹ') => "⠮",
        (I, 'ㄴ') => "⠟",
        _ => return None,
    };
    Some((sign, rest))
}

/// One syllable. `before_vowel`: the next syllable starts with ㅇ, so a lone 나, 다 … keeps its ㅏ.
fn syllable(letter: char, before_vowel: bool, contracted: bool) -> Option<String> {
    use jamo::{A, EO, FINAL_SIOT, FINAL_SSANG_SIOT, GIYEOK, PIEUP, SIOT, SSANG_GIYEOK, SSANG_SIOT};
    let (initial, vowel, last) = split(letter)?;
    let full = || [INITIALS[initial], VOWELS[vowel], FINALS[last]].concat();
    if !contracted {
        return Some(full());
    }
    // 것 and 껏.
    if vowel == EO && last == FINAL_SIOT && matches!(initial, GIYEOK | SSANG_GIYEOK) {
        return Some(if initial == GIYEOK { "⠸⠎".to_owned() } else { "⠠⠸⠎".to_owned() });
    }
    if vowel == A {
        return Some(match initial {
            GIYEOK => ["⠫", FINALS[last]].concat(),
            SSANG_GIYEOK => ["⠠⠫", FINALS[last]].concat(),
            SIOT => ["⠇", FINALS[last]].concat(),
            SSANG_SIOT => ["⠠⠇", FINALS[last]].concat(),
            // 라, 아 and 차 have no 약자.
            5 | 11 | 14 => full(),
            // 팠 would read as 폐.
            PIEUP if last == FINAL_SSANG_SIOT => full(),
            _ if last == 0 && before_vowel => full(),
            _ => [INITIALS[initial], FINALS[last]].concat(),
        });
    }
    Some(match rime(initial, vowel, last) {
        Some((sign, rest)) => [INITIALS[initial], sign, rest].concat(),
        None => full(),
    })
}

/// A jamo standing alone: 온표, then a consonant as a final or a vowel.
fn lone_jamo(letter: char) -> Option<String> {
    const CONSONANTS: &str = "ㄱㄲㄳㄴㄵㄶㄷㄹㄺㄻㄼㄽㄾㄿㅀㅁㅂㅄㅅㅆㅇㅈㅊㅋㅌㅍㅎ";
    const VOWEL_LETTERS: &str = "ㅏㅐㅑㅒㅓㅔㅕㅖㅗㅘㅙㅚㅛㅜㅝㅞㅟㅠㅡㅢㅣ";
    let sign = match letter {
        // These three are no finals: their parts are.
        'ㄸ' => "⠔⠔",
        'ㅃ' => "⠃⠃",
        'ㅉ' => "⠅⠅",
        _ => CONSONANTS.chars().position(|known| known == letter).map(|index| FINALS[index + 1])
            .or_else(|| VOWEL_LETTERS.chars().position(|known| known == letter).map(|index| VOWELS[index]))?,
    };
    Some([WHOLE, sign].concat())
}

/// Punctuation and signs in Korean text.
fn sign(letter: char) -> Option<&'static str> {
    Some(match letter {
        '.' | '。' => "⠲",
        '?' => "⠦",
        '!' => "⠖",
        ',' | '、' => "⠐",
        '·' | '•' | '‧' | 'ㆍ' | '・' => "⠐⠆",
        ':' => "⠐⠂",
        ';' => "⠰⠆",
        '/' => "⠸⠌",
        '“' => "⠦",
        '”' => "⠴",
        '‘' => "⠠⠦",
        '’' => "⠴⠄",
        '(' => "⠦⠄",
        ')' => "⠠⠴",
        '{' => "⠦⠂",
        '}' => "⠐⠴",
        '[' | '〔' | '【' => "⠦⠆",
        ']' | '〕' | '】' => "⠰⠴",
        '『' => "⠰⠦",
        '』' => "⠴⠆",
        '「' => "⠐⠦",
        '」' => "⠴⠂",
        '《' => "⠰⠶",
        '》' => "⠶⠆",
        '〈' => "⠐⠶",
        '〉' => "⠶⠂",
        '-' | '‐' | '‑' => "⠤",
        '–' | '—' | '―' => "⠤⠤",
        '~' | '∼' | '〜' => "⠈⠔",
        '*' | '※' => "⠐⠔",
        '○' => "⠸⠴⠇",
        '△' => "⠸⠬⠇",
        '□' => "⠸⠶⠇",
        '@' => "⠈⠁",
        '#' => "⠸⠹",
        '&' => "⠈⠯",
        '%' | '％' => "⠴⠏",
        '°' => "⠴⠙",
        '℃' => "⠴⠙⠠⠉",
        '₩' | '￦' => "⠈⠺",
        '$' => "⠈⠎",
        '¢' => "⠈⠉",
        '£' => "⠈⠇",
        '¥' => "⠈⠽",
        '€' => "⠈⠑",
        '+' => "⠢",
        '−' => "⠔",
        '×' => "⠡",
        '÷' => "⠌⠌",
        '=' => "⠒⠒",
        '>' => "⠢⠢",
        '<' => "⠔⠔",
        '→' => "⠒⠕",
        '←' => "⠪⠒",
        '↔' => "⠪⠒⠕",
        '_' => "⠨⠤",
        '\\' => "⠸⠡",
        _ => return None,
    })
}

/// Punctuation between Latin words (Unified English Braille).
fn latin_sign(letter: char) -> Option<&'static str> {
    Some(match letter {
        '.' => "⠲",
        ',' => "⠂",
        '-' => "⠤",
        '\'' | '’' => "⠄",
        '/' => "⠸⠌",
        '&' => "⠈⠯",
        '(' => "⠐⠣",
        ')' => "⠐⠜",
        ':' => "⠒",
        ';' => "⠆",
        '!' => "⠖",
        '?' => "⠦",
        '“' => "⠦",
        '”' => "⠴",
        '@' => "⠈⠁",
        '_' => "⠨⠤",
        '#' => "⠸⠹",
        '%' => "⠨⠴",
        '+' => "⠐⠖",
        '=' => "⠐⠶",
        '*' => "⠐⠔",
        _ => return None,
    })
}

/// A full-width ASCII letter as the ASCII one, and a Hanja as its Hangul reading.
fn plain(letter: char) -> char {
    match letter {
        '\u{FF01}'..='\u{FF5E}' => char::from_u32(u32::from(letter) - 0xFEE0).unwrap_or(letter),
        '\u{3400}'..='\u{4DBF}' | '\u{4E00}'..='\u{9FFF}' | '\u{F900}'..='\u{FAFF}' => crate::hanja::reading(letter).unwrap_or(letter),
        _ => letter,
    }
}

struct Writer {
    words: Vec<Word>,
    unknown: usize,
}

impl Writer {
    fn put(&mut self, piece: impl Into<String>) {
        let piece = piece.into();
        if piece.is_empty() {
            return;
        }
        match self.words.last_mut() {
            Some(word) => word.push(piece),
            None => self.words.push(vec![piece]),
        }
    }

    /// Puts `piece` where no line may end before it.
    fn join(&mut self, piece: &str) {
        match self.words.last_mut().and_then(|word| word.last_mut()) {
            Some(last) => last.push_str(piece),
            None => self.put(piece),
        }
    }

    fn space(&mut self) {
        if self.words.last().is_some_and(|word| !word.is_empty()) {
            self.words.push(Word::new());
        }
    }
}

fn is_hangul(letter: char) -> bool {
    split(letter).is_some() || ('\u{3131}'..='\u{3163}').contains(&letter)
}

/// A number from `at`: returns where it ends. A point, comma or hyphen between digits goes on
/// without a new 수표.
fn number(text: &[char], at: usize, out: &mut Writer) -> usize {
    let mut piece = NUMBER.to_owned();
    let mut index = at;
    while let Some(letter) = text.get(index) {
        let next_digit = text.get(index + 1).is_some_and(char::is_ascii_digit);
        match letter {
            '0' => piece.push('⠚'),
            '1'..='9' => piece.push_str(LETTERS[*letter as usize - '1' as usize]),
            '.' if next_digit => piece.push('⠲'),
            ',' if next_digit => piece.push('⠂'),
            '-' if next_digit => piece.push('⠤'),
            _ => break,
        }
        index += 1;
    }
    out.put(piece);
    index
}

/// Where the Latin text starting at `at` ends: after the last letter reached over spaces, digits
/// and ASCII punctuation.
fn latin_end(text: &[char], at: usize) -> usize {
    let mut end = at;
    for (index, letter) in text.iter().enumerate().skip(at) {
        if letter.is_ascii_alphabetic() {
            end = index + 1;
        } else if !(letter.is_whitespace() || letter.is_ascii_digit() || latin_sign(*letter).is_some()) {
            break;
        }
    }
    end
}

/// Letters, capitals, digits and punctuation of Latin text, one word per space.
fn latin(text: &[char], out: &mut Writer) {
    // The letter groups, to find three or more capital words in a row (대문자 구절표).
    let mut groups: Vec<(usize, usize)> = Vec::new();
    for (index, letter) in text.iter().enumerate() {
        if letter.is_ascii_alphabetic() {
            match groups.last_mut() {
                Some((_, end)) if *end == index => *end += 1,
                _ => groups.push((index, index + 1)),
            }
        }
    }
    let capital = |group: &(usize, usize)| text[group.0..group.1].iter().all(char::is_ascii_uppercase);
    let mut passages: Vec<(usize, usize)> = Vec::new();
    let mut first = 0;
    while first < groups.len() {
        let count = groups[first..].iter().take_while(|group| capital(group)).count();
        if count >= 3 {
            passages.push((groups[first].0, groups[first + count - 1].1));
        }
        first += count.max(1);
    }
    let in_passage = |index: usize| passages.iter().any(|(start, end)| (*start..*end).contains(&index));
    let mut index = 0;
    let mut open_quote = false;
    while index < text.len() {
        let letter = text[index];
        if passages.iter().any(|(start, _)| *start == index) {
            out.put([CAPITAL, CAPITAL, CAPITAL].concat());
        }
        if letter.is_whitespace() {
            out.space();
        } else if letter.is_ascii_digit() {
            index = number(text, index, out);
            // a to j after a number would read as digits.
            if text.get(index).is_some_and(|next| matches!(next, 'a'..='j')) {
                out.join("⠰");
            }
            continue;
        } else if letter.is_ascii_uppercase() && !in_passage(index) {
            let count = text[index..].iter().take_while(|letter| letter.is_ascii_uppercase()).count();
            let mut piece = if count > 1 { [CAPITAL, CAPITAL].concat() } else { CAPITAL.to_owned() };
            for letter in &text[index..index + count] {
                piece.push_str(LETTERS[*letter as usize - 'A' as usize]);
            }
            if count > 1 && text.get(index + count).is_some_and(char::is_ascii_lowercase) {
                piece.push_str(CAPITAL_END);
            }
            out.put(piece);
            index += count;
            continue;
        } else if letter.is_ascii_alphabetic() {
            out.put(LETTERS[letter.to_ascii_lowercase() as usize - 'a' as usize]);
        } else if letter == '"' {
            open_quote = !open_quote;
            out.put(if open_quote { "⠦" } else { "⠴" });
        } else if let Some(sign) = latin_sign(letter) {
            out.put(sign);
        }
        index += 1;
        if passages.iter().any(|(_, end)| *end == index) {
            out.join(CAPITAL_END);
        }
    }
}

/// `text`, one paragraph, as braille words. `unknown` counts the signs that have no braille here;
/// each is written as ⠿.
pub(crate) fn translate(text: &str, contracted: bool, unknown: &mut usize) -> Vec<Word> {
    let text: Vec<char> = text.chars().map(plain).collect();
    let korean = text.iter().copied().any(is_hangul);
    let mut out = Writer { words: vec![Word::new()], unknown: 0 };
    let mut index = 0;
    let (mut double_open, mut single_open) = (false, false);
    while index < text.len() {
        let letter = text[index];
        let before = index.checked_sub(1).map(|index| text[index]);
        let after = text.get(index + 1).copied();
        if letter.is_whitespace() {
            out.space();
        } else if letter.is_ascii_digit() {
            index = number(&text, index, &mut out);
            continue;
        } else if letter.is_ascii_alphabetic() {
            let end = latin_end(&text, index);
            if korean {
                out.put(ROMAN);
            }
            latin(&text[index..end], &mut out);
            let closes = text.get(end).is_some_and(|next| next.is_ascii_digit() || matches!(next, ')' | ']' | '}' | '”' | '’' | '"' | '\'' | '」' | '』' | '》' | '〉'));
            if korean && !closes {
                out.join(ROMAN_END);
            }
            index = end;
            continue;
        } else if let Some((initial, vowel, _)) = split(letter) {
            let starts = before.is_none_or(|before| !before.is_alphanumeric());
            if starts && contracted {
                let found = PHRASES.iter().find(|(phrase, _)| {
                    phrase.chars().count() <= text.len() - index && phrase.chars().zip(&text[index..]).all(|(a, b)| a == *b)
                });
                if let Some((phrase, sign)) = found {
                    out.put(*sign);
                    index += phrase.chars().count();
                    continue;
                }
            }
            let next_vowel = after.and_then(split).is_some_and(|(initial, _, _)| initial == jamo::IEUNG);
            let Some(piece) = syllable(letter, next_vowel, contracted) else { break };
            // After a number these would read as more digits.
            if before.is_some_and(|before| before.is_ascii_digit())
                && (matches!(initial, 2 | 3 | 6 | 15 | 16 | 17 | 18) || (contracted && piece.starts_with('⠛')))
            {
                out.space();
            }
            let open = before.and_then(split).filter(|(_, _, last)| *last == 0).map(|(_, vowel, _)| vowel);
            let parted = initial == jamo::IEUNG && match vowel {
                jamo::YE => open.is_some(),
                jamo::AE => open.is_some_and(|vowel| matches!(vowel, 2 | 9 | 13 | 14)),
                _ => false,
            };
            out.put(if parted { [SEPARATOR, &piece].concat() } else { piece });
        } else if let Some(piece) = lone_jamo(letter) {
            out.put(piece);
        } else if letter == '…' || letter == '⋯' {
            // 줄임표: one mark however many dots are written.
            while text.get(index + 1).is_some_and(|next| *next == letter) {
                index += 1;
            }
            out.put("⠠⠠⠠");
        } else if letter == '"' {
            double_open = !double_open;
            out.put(if double_open { "⠦" } else { "⠴" });
        } else if letter == '\'' {
            let inside = before.is_some_and(char::is_alphanumeric) && after.is_some_and(char::is_alphanumeric);
            if inside && !single_open {
                out.put("⠄");
            } else {
                single_open = !single_open;
                out.put(if single_open { "⠠⠦" } else { "⠴⠄" });
            }
        } else if let Some(sign) = sign(letter) {
            // Closing signs stay with what they close.
            if matches!(letter, '.' | ',' | '?' | '!' | ')' | ']' | '}' | '”' | '’' | '」' | '』' | '》' | '〉' | ':' | ';' | '%') {
                out.join(sign);
            } else {
                out.put(sign);
            }
        } else if !letter.is_control() && !matches!(letter, '\u{200B}'..='\u{200F}' | '\u{FEFF}' | '\u{FE0E}' | '\u{FE0F}') {
            out.unknown += 1;
            out.put(WHOLE);
        }
        index += 1;
    }
    while out.words.last().is_some_and(Vec::is_empty) {
        out.words.pop();
    }
    *unknown += out.unknown;
    out.words
}

/// The plain text of inlines; a note shows as 주 and its number.
fn inline_text(inlines: &[ReadingInline], content: &ReadingContent) -> String {
    inlines.iter().map(|inline| match inline {
        ReadingInline::Text { text, .. } => text.clone(),
        ReadingInline::Equation(script) => script.clone(),
        ReadingInline::Note(index) => content.notes.get(*index)
            .map(|note| format!("({}주 {})", if note.endnote { "미" } else { "각" }, note.number)).unwrap_or_default(),
    }).collect()
}

/// The text lines `blocks` read as; the flag marks headings. A tab parts table cells.
fn block_lines(blocks: &[ReadingBlock], content: &ReadingContent, out: &mut Vec<(String, bool)>) {
    for block in blocks {
        match block {
            ReadingBlock::Paragraph(line) => {
                let text = inline_text(&line.inlines, content);
                let text = if line.head.is_empty() { text } else { format!("{} {text}", line.head) };
                out.extend(text.split('\n').enumerate().map(|(index, text)| (text.to_owned(), index == 0 && line.level.is_some())));
            }
            ReadingBlock::Table { rows, caption } => {
                block_lines(caption, content, out);
                for row in rows {
                    let cells: Vec<String> = row.iter().map(|cell| {
                        let mut lines = Vec::new();
                        block_lines(&cell.blocks, content, &mut lines);
                        lines.into_iter().map(|(text, _)| text.replace('\t', " ")).collect::<Vec<_>>().join(" ")
                    }).collect();
                    if !cells.is_empty() {
                        out.push((cells.join("\t"), false));
                    }
                }
            }
            ReadingBlock::Picture { description, caption, .. } => {
                let description = description.trim();
                out.push((if description.is_empty() { "[그림]".to_owned() } else { format!("[그림: {}]", description.replace(['\r', '\n'], " ")) }, false));
                block_lines(caption, content, out);
            }
            ReadingBlock::Box { description, blocks } => {
                if blocks.is_empty() && !description.trim().is_empty() {
                    out.push((format!("[그림: {}]", description.trim().replace(['\r', '\n'], " ")), false));
                }
                block_lines(blocks, content, out);
            }
        }
    }
}

/// The whole document: its body, then its notes.
pub(crate) fn document(content: &ReadingContent, contracted: bool, unknown: &mut usize) -> Vec<BrailleParagraph> {
    let mut lines = Vec::new();
    block_lines(&content.blocks, content, &mut lines);
    for note in &content.notes {
        let from = lines.len();
        block_lines(&note.blocks, content, &mut lines);
        let label = format!("{}주 {}", if note.endnote { "미" } else { "각" }, note.number);
        match lines.get_mut(from) {
            Some((text, _)) => text.insert_str(0, &format!("{label}. ")),
            None => lines.push((label, false)),
        }
    }
    lines.iter().map(|(text, heading)| paragraph(text, *heading, contracted, unknown)).collect()
}

fn paragraph(text: &str, heading: bool, contracted: bool, unknown: &mut usize) -> BrailleParagraph {
    let mut words = Vec::new();
    for (index, cell) in text.split('\t').enumerate() {
        // An empty word between two words leaves two blank cells.
        if index > 0 {
            words.push(Word::new());
        }
        words.extend(translate(cell, contracted, unknown));
    }
    BrailleParagraph { words, heading }
}

/// Plain text, one paragraph a line.
pub(crate) fn plain_text(text: &str, contracted: bool, unknown: &mut usize) -> Vec<BrailleParagraph> {
    text.replace("\r\n", "\n").split(['\n', '\r']).map(|line| paragraph(line, false, contracted, unknown)).collect()
}

/// The lines of one paragraph: words kept whole where they fit, and one longer than a line
/// divided between its pieces.
fn wrap(paragraph: &BrailleParagraph, cells: usize) -> Vec<String> {
    let mut lines = Vec::new();
    // 문단의 첫 줄은 두 칸 들여 쓴다.
    let mut line: Vec<char> = vec![BLANK; 2];
    let mut started = false;
    let mut gap = 0;
    for word in &paragraph.words {
        let length: usize = word.iter().map(|piece| piece.chars().count()).sum();
        if length == 0 {
            gap += 1;
            continue;
        }
        let space = if started { 1 + gap } else { 0 };
        gap = 0;
        if started && line.len() + space + length > cells {
            lines.push(std::mem::take(&mut line));
        } else {
            line.extend(std::iter::repeat_n(BLANK, space));
        }
        started = true;
        for piece in word {
            let size = piece.chars().count();
            if line.len() + size > cells && !line.iter().all(|cell| *cell == BLANK) {
                lines.push(std::mem::take(&mut line));
            }
            for cell in piece.chars() {
                if line.len() >= cells {
                    lines.push(std::mem::take(&mut line));
                }
                line.push(cell);
            }
        }
    }
    if !started {
        line.clear();
    }
    lines.push(line);
    lines.into_iter().map(|line| line.into_iter().collect()).collect()
}

/// The pages of a braille sheet, each a list of lines. The page number stands at the right end
/// of a page's last line.
pub(crate) fn pages(paragraphs: &[BrailleParagraph], settings: BrailleSettings) -> Vec<Vec<String>> {
    let cells = settings.cells.clamp(*BrailleSettings::CELLS.start(), *BrailleSettings::CELLS.end());
    let rows = settings.lines.clamp(*BrailleSettings::LINES.start(), *BrailleSettings::LINES.end());
    let room = rows - usize::from(settings.page_numbers);
    let mut pages: Vec<Vec<String>> = vec![Vec::new()];
    for paragraph in paragraphs {
        let lines = wrap(paragraph, cells);
        let filled = pages.last().map_or(0, Vec::len);
        if paragraph.heading && filled > 0 {
            // A heading never stands alone at the foot of a page.
            if filled + 1 + lines.len() + 1 > room {
                pages.push(Vec::new());
            } else if let Some(page) = pages.last_mut() {
                page.push(String::new());
            }
        }
        for line in lines {
            if pages.last().is_some_and(|page| page.len() >= room) {
                pages.push(Vec::new());
            }
            if let Some(page) = pages.last_mut() {
                page.push(line);
            }
        }
    }
    if pages.len() > 1 && pages.last().is_some_and(Vec::is_empty) {
        pages.pop();
    }
    if settings.page_numbers {
        for (index, page) in pages.iter_mut().enumerate() {
            page.resize(room, String::new());
            let mut out = Writer { words: vec![Word::new()], unknown: 0 };
            let digits: Vec<char> = (index + 1).to_string().chars().collect();
            number(&digits, 0, &mut out);
            let shown: String = out.words.concat().concat();
            let pad = cells.saturating_sub(shown.chars().count());
            page.push(std::iter::repeat_n(BLANK, pad).collect::<String>() + &shown);
        }
    }
    pages
}

/// Unicode braille text: a line break after every line and a blank line between pages.
pub(crate) fn unicode_text(pages: &[Vec<String>]) -> String {
    pages.iter().map(|page| page.iter().map(|line| format!("{line}\r\n")).collect::<String>()).collect::<Vec<_>>().join("\r\n")
}

/// Braille ASCII (.brf): one character a cell, pages ended by a form feed.
pub(crate) fn braille_ascii(pages: &[Vec<String>]) -> Vec<u8> {
    const CELLS: &[u8; 64] = b" A1B'K2L@CIF/MSP\"E3H9O6R^DJG>NTQ,*5<-U8V.%[$+X!&;:4\\0Z7(_?W]#Y)=";
    let mut out = Vec::new();
    for page in pages {
        for line in page {
            let row: Vec<u8> = line.chars().map(|cell| {
                u32::from(cell).checked_sub(0x2800).and_then(|dots| CELLS.get(dots as usize)).copied().unwrap_or(b' ')
            }).collect();
            out.extend(row.trim_ascii_end());
            out.extend(b"\r\n");
        }
        out.push(0x0C);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cells(text: &str) -> String {
        translate(text, true, &mut 0).into_iter().map(|word| word.concat()).collect::<Vec<_>>().join(" ")
    }

    #[test]
    fn syllables_follow_the_rules_for_contractions() {
        for (text, expected) in [
            ("가나다", "⠫⠉⠊"), ("나이", "⠉⠣⠕"), ("성청", "⠠⠻⠰⠻"), ("것", "⠸⠎"), ("서예", "⠠⠎⠤⠌"), ("그리고", "⠁⠥"),
            ("팠다", "⠙⠣⠌⠊"), ("1,200", "⠼⠁⠂⠃⠚⠚"), ("3명", "⠼⠉ ⠑⠻"), ("넋", "⠉⠹⠄"),
        ] {
            assert_eq!(cells(text), expected, "{text}");
        }
    }

    #[test]
    fn braille_ascii_has_one_character_a_cell() {
        assert_eq!(braille_ascii(&[vec!["⠁⠃⠼⠿".to_owned()]]), b"AB#=\r\n\x0C");
    }
}
