//! Hangul's 찾기 선택 사항: how a 찾을 내용 matches document text.
//!
//! Searches started from the 찾기 and 찾아 바꾸기 dialogs run under [`with_search_options`]; every other
//! caller (macros, agents, tests) keeps exact, case-sensitive matching.

use std::cell::Cell;
use std::ops::Range;

#[path = "search_expression.rs"]
mod expression;

/// The options of Hangul's 찾기 dialog that change what matches.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SearchOptions {
    /// 대소문자 구별.
    pub match_case: bool,
    /// 온전한 낱말: a match may not touch letters or digits on either side.
    pub whole_word: bool,
    /// 여러 단어 찾기: the 찾을 내용 lists alternatives separated by commas.
    pub multiple_words: bool,
    /// 아무개 문자: `?` stands for one character and `*` for any run of characters.
    pub wildcards: bool,
    /// 띄어쓰기 무시: spaces in either text do not take part in matching.
    pub ignore_spaces: bool,
    /// 한글로 한자 찾기: a 한자 in the text matches the 한글 reading typed for it.
    pub hanja_by_reading: bool,
    /// 자소 단위 찾기: 한글 is matched letter by letter, so ㄱ finds 가 and 한 finds 한국 and 하늘.
    pub by_jamo: bool,
    /// 조사 자동 교정: a replacement fixes the following particle (은/는, 이/가, 을/를, 과/와, 으로/로).
    pub correct_particles: bool,
    /// 조건식 사용: the 찾을 내용 is an expression (`search_expression`).
    pub expression: bool,
}

impl SearchOptions {
    /// Plain literal matching, used outside the 찾기 dialogs.
    pub const EXACT: Self = Self {
        match_case: true, whole_word: false, multiple_words: false, wildcards: false, ignore_spaces: false,
        hanja_by_reading: false, by_jamo: false, correct_particles: false, expression: false,
    };
}

thread_local! {
    static ACTIVE: Cell<SearchOptions> = const { Cell::new(SearchOptions::EXACT) };
    static HANJA_READER: Cell<Option<fn(char) -> Option<char>>> = const { Cell::new(None) };
}

/// Runs `action` with `options` governing every text search it makes on this thread.
pub fn with_search_options<T>(options: SearchOptions, action: impl FnOnce() -> T) -> T {
    struct Restore(SearchOptions);
    impl Drop for Restore {
        fn drop(&mut self) {
            ACTIVE.with(|active| active.set(self.0));
        }
    }
    let _restore = Restore(ACTIVE.with(|active| active.replace(options)));
    action()
}

/// Gives the matcher the 한자 reading table used by 한글로 한자 찾기.
pub fn install_hanja_reader(reader: fn(char) -> Option<char>) {
    HANJA_READER.with(|cell| cell.set(Some(reader)));
}

/// The options in force on this thread.
pub fn active_search_options() -> SearchOptions {
    ACTIVE.with(Cell::get)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Token {
    Char(char),
    AnyOne,
    AnyRun,
}

fn tokens(needle: &str, options: SearchOptions) -> Vec<Token> {
    needle.chars()
        .filter(|ch| !(options.ignore_spaces && ch.is_whitespace()))
        .map(|ch| match ch {
            '?' if options.wildcards => Token::AnyOne,
            '*' if options.wildcards => Token::AnyRun,
            ch => Token::Char(ch),
        })
        .collect()
}

fn same(left: char, right: char, match_case: bool) -> bool {
    left == right || (!match_case && left.to_lowercase().eq(right.to_lowercase()))
}

/// Matches `pattern` at character `at`, returning the character index just past the match.
fn match_at(chars: &[(usize, char)], at: usize, pattern: &[Token], options: SearchOptions, first: bool) -> Option<usize> {
    let mut at = at;
    if options.ignore_spaces && !first && !pattern.is_empty() {
        while chars.get(at).is_some_and(|(_, ch)| ch.is_whitespace()) {
            at += 1;
        }
    }
    let Some((token, rest)) = pattern.split_first() else { return Some(at) };
    match *token {
        Token::Char(wanted) => {
            let (_, ch) = *chars.get(at)?;
            let reads = options.hanja_by_reading
                && HANJA_READER.with(Cell::get).and_then(|reader| reader(ch)) == Some(wanted);
            (reads || same(ch, wanted, options.match_case)).then(|| match_at(chars, at + 1, rest, options, false)).flatten()
        }
        Token::AnyOne => {
            chars.get(at)?;
            match_at(chars, at + 1, rest, options, false)
        }
        // Shortest run first, as Hangul highlights the nearest end.
        Token::AnyRun => (at..=chars.len()).find_map(|end| match_at(chars, end, rest, options, false)),
    }
}

fn is_word(ch: char) -> bool {
    ch.is_alphanumeric()
}

const INITIALS: [char; 19] = [
    'ㄱ', 'ㄲ', 'ㄴ', 'ㄷ', 'ㄸ', 'ㄹ', 'ㅁ', 'ㅂ', 'ㅃ', 'ㅅ', 'ㅆ', 'ㅇ', 'ㅈ', 'ㅉ', 'ㅊ', 'ㅋ', 'ㅌ', 'ㅍ', 'ㅎ',
];
const FINALS: [char; 27] = [
    'ㄱ', 'ㄲ', 'ㄳ', 'ㄴ', 'ㄵ', 'ㄶ', 'ㄷ', 'ㄹ', 'ㄺ', 'ㄻ', 'ㄼ', 'ㄽ', 'ㄾ', 'ㄿ', 'ㅀ', 'ㅁ', 'ㅂ', 'ㅄ', 'ㅅ', 'ㅆ',
    'ㅇ', 'ㅈ', 'ㅊ', 'ㅋ', 'ㅌ', 'ㅍ', 'ㅎ',
];

/// The letters of `ch` for 자소 단위 찾기: a precomposed syllable gives its 초성, 중성 and 종성 as
/// compatibility jamo, anything else stands for itself.
fn letters(ch: char, out: &mut impl FnMut(char)) {
    let code = u32::from(ch);
    if !(0xAC00..=0xD7A3).contains(&code) {
        return out(ch);
    }
    let index = code - 0xAC00;
    out(INITIALS[(index / 588) as usize]);
    out(char::from_u32(0x314F + index % 588 / 28).unwrap_or(ch));
    if index % 28 != 0 {
        out(FINALS[(index % 28 - 1) as usize]);
    }
}

fn find_one(text: &str, pattern: &[Token], options: SearchOptions) -> Vec<Range<usize>> {
    if pattern.iter().all(|token| *token == Token::AnyRun) {
        return Vec::new();
    }
    if options.by_jamo {
        return find_by_jamo(text, pattern, options);
    }
    let chars: Vec<(usize, char)> = text.char_indices().collect();
    let byte = |index: usize| chars.get(index).map_or(text.len(), |(offset, _)| *offset);
    let mut found = Vec::new();
    let mut start = 0;
    while start < chars.len() {
        if options.ignore_spaces && chars[start].1.is_whitespace() {
            start += 1;
            continue;
        }
        let end = match_at(&chars, start, pattern, options, true).filter(|end| *end > start);
        let bounded = end.filter(|end| {
            !options.whole_word
                || (start.checked_sub(1).is_none_or(|before| !is_word(chars[before].1))
                    && chars.get(*end).is_none_or(|(_, after)| !is_word(*after)))
        });
        match bounded {
            Some(end) => {
                found.push(byte(start)..byte(end));
                start = end;
            }
            None => start += 1,
        }
    }
    found
}

/// 자소 단위 찾기: the pattern's letters are looked for in the text's letters; a match covers
/// every character it touches.
fn find_by_jamo(text: &str, pattern: &[Token], options: SearchOptions) -> Vec<Range<usize>> {
    let mut wanted = Vec::new();
    for token in pattern {
        match *token {
            Token::Char(ch) => letters(ch, &mut |letter| wanted.push(Token::Char(letter))),
            other => wanted.push(other),
        }
    }
    // Each letter with the byte range of the character it came from.
    let mut chars: Vec<(usize, char)> = Vec::new();
    let mut ends: Vec<usize> = Vec::new();
    for (offset, ch) in text.char_indices() {
        letters(ch, &mut |letter| {
            chars.push((offset, letter));
            ends.push(offset + ch.len_utf8());
        });
    }
    let plain = SearchOptions { hanja_by_reading: false, ..options };
    let mut found = Vec::new();
    let mut start = 0;
    while start < chars.len() {
        if options.ignore_spaces && chars[start].1.is_whitespace() {
            start += 1;
            continue;
        }
        match match_at(&chars, start, &wanted, plain, true).filter(|end| *end > start) {
            Some(end) => {
                let stop = ends[end - 1];
                found.push(chars[start].0..stop);
                // The next match starts at the next character, not inside this one.
                start = end;
                while start < chars.len() && chars[start].0 < stop {
                    start += 1;
                }
            }
            None => start += 1,
        }
    }
    // Two matches inside one character are one.
    found.dedup_by(|next, kept| next.start < kept.end);
    found
}

/// Every non-overlapping match of `needle` in `text` under the active options, in text order.
pub fn search_matches(text: &str, needle: &str) -> Vec<Range<usize>> {
    let options = active_search_options();
    if options == SearchOptions::EXACT {
        return text.match_indices(needle).map(|(start, matched)| start..start + matched.len()).collect();
    }
    if options.expression {
        return expression::matches(text, needle, options.match_case, |chars, start, end| {
            !options.whole_word
                || (start.checked_sub(1).is_none_or(|before| !is_word(chars[before].1))
                    && chars.get(end).is_none_or(|(_, after)| !is_word(*after)))
        });
    }
    let alternatives: Vec<&str> = if options.multiple_words {
        needle.split(',').map(str::trim).filter(|word| !word.is_empty()).collect()
    } else {
        vec![needle]
    };
    let mut found: Vec<Range<usize>> = alternatives.iter()
        .flat_map(|word| find_one(text, &tokens(word, options), options))
        .collect();
    found.sort_by_key(|range| (range.start, std::cmp::Reverse(range.end)));
    let mut kept: Vec<Range<usize>> = Vec::with_capacity(found.len());
    for range in found {
        if kept.last().is_none_or(|last| range.start >= last.end) {
            kept.push(range);
        }
    }
    kept
}

/// Whether the whole of `slice` is one match of `needle` under the active options.
pub fn matches_search(slice: &str, needle: &str) -> bool {
    search_matches(slice, needle).first().is_some_and(|range| *range == (0..slice.len()))
}

/// Particles whose form follows the final consonant of the word before them: (after a consonant,
/// after a vowel). 으로/로 also takes 로 after ㄹ.
const PARTICLES: [(&str, &str); 5] = [("으로", "로"), ("은", "는"), ("이", "가"), ("을", "를"), ("과", "와")];

/// The final consonant index (0 for none) of a precomposed Hangul syllable.
fn final_consonant(ch: char) -> Option<u32> {
    let code = u32::from(ch);
    (0xAC00..=0xD7A3).contains(&code).then(|| (code - 0xAC00) % 28)
}

/// With 조사 자동 교정 active, widens a replacement of `range` in `text` so the particle right after it
/// agrees with the new word. Returns the range to replace and the text to put there.
pub fn particle_corrected(text: &str, range: Range<usize>, replacement: &str) -> (Range<usize>, String) {
    let unchanged = (range.clone(), replacement.to_owned());
    if !active_search_options().correct_particles {
        return unchanged;
    }
    let Some(jong) = replacement.chars().last().and_then(final_consonant) else { return unchanged };
    let Some(after) = text.get(range.end..) else { return unchanged };
    for (consonant, vowel) in PARTICLES {
        let Some(present) = [consonant, vowel].into_iter().find(|form| {
            after.strip_prefix(form).is_some_and(|rest| rest.chars().next().is_none_or(|next| !is_word(next)))
        }) else {
            continue;
        };
        let wanted = if consonant == "으로" {
            if jong == 0 || jong == 8 { vowel } else { consonant }
        } else if jong == 0 {
            vowel
        } else {
            consonant
        };
        if present == wanted {
            return unchanged;
        }
        return (range.start..range.end + present.len(), format!("{replacement}{wanted}"));
    }
    unchanged
}

#[cfg(test)]
mod tests {
    use super::*;

    fn all() -> SearchOptions {
        SearchOptions { match_case: true, ..SearchOptions::EXACT }
    }

    fn ranges<'a>(text: &'a str, needle: &str, options: SearchOptions) -> Vec<&'a str> {
        with_search_options(options, || search_matches(text, needle)).into_iter().map(|range| &text[range]).collect()
    }

    #[test]
    fn jamo_search_matches_letter_by_letter() {
        let jamo = SearchOptions { by_jamo: true, ..all() };
        assert_eq!(ranges("가나 각 고기", "ㄱ", jamo), ["가", "각", "고", "기"]);
        assert_eq!(ranges("한국 하늘 한", "한", jamo), ["한", "하늘", "한"]);
        assert_eq!(ranges("학교 abc", "ㄱㄱ", jamo), ["학교"]);
        assert_eq!(ranges("abc Abc", "ab", jamo), ["ab"]);
        assert!(ranges("나라", "ㄱ", jamo).is_empty());
    }

    #[test]
    fn exact_matching_stays_literal_outside_the_dialog() {
        assert_eq!(search_matches("Abc abc", "abc"), [4..7]);
        assert!(matches_search("abc", "abc"));
        assert!(!matches_search("Abc", "abc"));
    }

    #[test]
    fn each_option_changes_matching_as_hangul_does() {
        assert_eq!(ranges("Abc abc", "abc", SearchOptions { match_case: false, ..all() }), ["Abc", "abc"]);
        assert_eq!(ranges("한글 한글날 한글", "한글", SearchOptions { whole_word: true, ..all() }), ["한글", "한글"]);
        assert_eq!(ranges("사과와 배, 감", "사과, 감", SearchOptions { multiple_words: true, ..all() }), ["사과", "감"]);
        assert_eq!(ranges("가나다 가라다", "가?다", SearchOptions { wildcards: true, ..all() }), ["가나다", "가라다"]);
        assert_eq!(ranges("가나 다라마", "가*라", SearchOptions { wildcards: true, ..all() }), ["가나 다라"]);
        assert_eq!(ranges("대 한 민국 대한민국", "대한 민국", SearchOptions { ignore_spaces: true, ..all() }),
            ["대 한 민국", "대한민국"]);
        assert_eq!(ranges("a*b", "a*b", all()), ["a*b"]);
    }

    #[test]
    fn hanja_match_their_hangul_reading_when_asked() {
        install_hanja_reader(|ch| (ch == '韓').then_some('한'));
        assert_eq!(ranges("韓국 한국", "한국", SearchOptions { hanja_by_reading: true, ..all() }), ["韓국", "한국"]);
        assert_eq!(ranges("韓국 한국", "한국", all()), ["한국"]);
    }

    #[test]
    fn particles_follow_the_replacement_word() {
        let on = SearchOptions { correct_particles: true, ..all() };
        let text = "사과를 먹고 배는 남겼다";
        let corrected = with_search_options(on, || particle_corrected(text, 0..6, "귤"));
        assert_eq!(corrected, (0..9, "귤을".to_owned()));
        let kept = with_search_options(on, || particle_corrected(text, 17..20, "포도"));
        assert_eq!(kept, (17..20, "포도".to_owned()));
        let towards = with_search_options(on, || particle_corrected("집으로 간다", 0..3, "학교"));
        assert_eq!(towards, (0..9, "학교로".to_owned()));
        let off = particle_corrected(text, 0..6, "귤");
        assert_eq!(off, (0..6, "귤".to_owned()));
    }
}
