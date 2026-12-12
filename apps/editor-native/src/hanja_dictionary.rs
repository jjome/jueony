//! Hangul's 한자 입력 tools beyond one syllable: 부수/총획수로 입력 (Ctrl+F9), 새김 입력
//! (Ctrl+Shift+F9) and whole-word conversion on F9. Radicals and strokes come from the Unicode
//! Unihan database (`kRSUnicode`, `kTotalStrokes`); words and meanings (새김) from libhangul's
//! Hanja dictionary (BSD licence, see resources/hanja/LIBHANGUL-LICENSE.txt).

use std::collections::HashMap;
use std::sync::OnceLock;

const RADICALS: &str = include_str!("../resources/hanja/hanja_radicals.tsv");
const MEANINGS: &str = include_str!("../resources/hanja/hanja_meanings.tsv");
const WORDS: &str = include_str!("../resources/hanja/hanja_words.tsv");

/// One Hanja by its Kangxi radical (1–214), its strokes outside the radical and in all.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct RadicalEntry {
    pub(crate) hanja: char,
    pub(crate) radical: u8,
    pub(crate) extra: u8,
    pub(crate) total: u8,
}

struct Tables {
    radicals: Vec<RadicalEntry>,
    meanings: HashMap<char, &'static str>,
    words: HashMap<&'static str, Vec<&'static str>>,
}

fn tables() -> &'static Tables {
    static TABLES: OnceLock<Tables> = OnceLock::new();
    TABLES.get_or_init(|| {
        let radicals = RADICALS.lines().filter_map(|line| {
            let mut parts = line.split('\t');
            let hanja = parts.next()?.chars().next()?;
            let radical = parts.next()?.parse().ok()?;
            let extra = parts.next()?.parse::<i16>().ok()?.max(0) as u8;
            let total = parts.next()?.parse().ok()?;
            Some(RadicalEntry { hanja, radical, extra, total })
        }).collect();
        let meanings = MEANINGS.lines().filter_map(|line| {
            let (hanja, meaning) = line.split_once('\t')?;
            Some((hanja.chars().next()?, meaning))
        }).collect();
        let mut words: HashMap<&'static str, Vec<&'static str>> = HashMap::new();
        for line in WORDS.lines() {
            if let Some((hangul, hanja)) = line.split_once('\t') {
                words.entry(hangul).or_default().push(hanja);
            }
        }
        Tables { radicals, meanings, words }
    })
}

/// The Kangxi radical glyph for radical `number` (1–214), from the Kangxi Radicals block.
pub(crate) fn radical_glyph(number: u8) -> Option<char> {
    (1..=214).contains(&number).then(|| char::from_u32(0x2F00 + u32::from(number) - 1)).flatten()
}

/// The strokes of radical `number` itself: what most of its Hanja count before their own strokes.
pub(crate) fn radical_strokes(number: u8) -> Option<u8> {
    let mut counts: HashMap<u8, usize> = HashMap::new();
    for entry in tables().radicals.iter().filter(|entry| entry.radical == number) {
        *counts.entry(entry.total.saturating_sub(entry.extra)).or_default() += 1;
    }
    counts.into_iter().max_by_key(|(strokes, count)| (*count, std::cmp::Reverse(*strokes))).map(|(strokes, _)| strokes)
}

/// 부수/총획수로 입력: the Hanja under `radical` with `extra` strokes besides it (any count for
/// `None`), fewest strokes first.
pub(crate) fn by_radical(radical: u8, extra: Option<u8>) -> Vec<RadicalEntry> {
    let mut found: Vec<RadicalEntry> = tables().radicals.iter().copied()
        .filter(|entry| entry.radical == radical && extra.is_none_or(|extra| entry.extra == extra)).collect();
    found.sort_by_key(|entry| (entry.extra, entry.hanja));
    found
}

/// The Hanja with `total` strokes in all, by radical.
pub(crate) fn by_total_strokes(total: u8) -> Vec<RadicalEntry> {
    let mut found: Vec<RadicalEntry> = tables().radicals.iter().copied().filter(|entry| entry.total == total).collect();
    found.sort_by_key(|entry| (entry.radical, entry.extra, entry.hanja));
    found
}

/// The 새김 (meaning and reading) of a Hanja, such as "나라 이름 한, 한나라 한".
pub(crate) fn meaning(hanja: char) -> Option<&'static str> {
    tables().meanings.get(&hanja).copied()
}

/// 새김 입력: the Hanja whose 새김 contains `text` (such as "나라"), at most `limit` of them.
pub(crate) fn by_meaning(text: &str, limit: usize) -> Vec<(char, &'static str)> {
    // Spaces do not count, so 나라이름 finds "나라 이름 한".
    let compact = |text: &str| text.chars().filter(|ch| !ch.is_whitespace()).collect::<String>();
    let text = compact(text);
    if text.is_empty() {
        return Vec::new();
    }
    let mut found: Vec<(char, &'static str)> = tables().meanings.iter()
        .filter(|(_, meaning)| compact(meaning).contains(&text)).map(|(hanja, meaning)| (*hanja, *meaning)).collect();
    // A 새김 that starts with the text comes first, then the shorter one.
    found.sort_by_key(|(hanja, meaning)| (!compact(meaning).starts_with(&text), meaning.len(), *hanja));
    found.truncate(limit);
    found
}

/// The radical and strokes of one Hanja, if Unihan lists it.
pub(crate) fn radical_of(hanja: char) -> Option<RadicalEntry> {
    tables().radicals.iter().copied().find(|entry| entry.hanja == hanja)
}

/// 한자 사전: dictionary words written with `hanja`, as (Hangul, Hanja) pairs, shortest first.
pub(crate) fn words_with(hanja: char, limit: usize) -> Vec<(&'static str, &'static str)> {
    let mut found: Vec<(&'static str, &'static str)> = tables().words.iter()
        .flat_map(|(hangul, written)| written.iter().map(move |written| (*hangul, *written)))
        .filter(|(_, written)| written.chars().count() > 1 && written.contains(hanja))
        .collect();
    found.sort_by_key(|(hangul, written)| (written.chars().count(), *hangul, *written));
    found.truncate(limit);
    found
}

/// The Hangul reading the dictionary gives a Hanja word, such as 한국 for 韓國.
pub(crate) fn word_reading(written: &str) -> Option<&'static str> {
    tables().words.iter().filter(|(_, list)| list.contains(&written)).map(|(hangul, _)| *hangul).min()
}

/// The Hanja words written for a Hangul word, as the dictionary lists them.
pub(crate) fn words(hangul: &str) -> &'static [&'static str] {
    tables().words.get(hangul).map_or(&[], Vec::as_slice)
}

/// The longest dictionary word that ends `before` (the text before the caret), at least two
/// syllables: (its length in bytes, the Hangul word, its Hanja words).
pub(crate) fn word_ending(before: &str) -> Option<(usize, &'static str, &'static [&'static str])> {
    let syllables: Vec<(usize, char)> = before.char_indices().rev().take_while(|(_, ch)| ('가'..='힣').contains(ch)).take(10).collect();
    for count in (2..=syllables.len()).rev() {
        let start = syllables[count - 1].0;
        let candidate = &before[start..];
        if let Some((hangul, written)) = tables().words.get_key_value(candidate) {
            return Some((candidate.len(), hangul, written.as_slice()));
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::{by_meaning, by_radical, by_total_strokes, meaning, radical_glyph, radical_strokes, word_ending, words};

    #[test]
    fn radicals_meanings_and_words_come_from_the_tables() {
        assert_eq!(radical_glyph(1), Some('⼀'));
        assert_eq!(radical_glyph(178), Some('⾱'));
        assert_eq!(radical_glyph(215), None);
        assert_eq!(radical_strokes(178), Some(9), "韋 has nine strokes");
        assert!(by_radical(178, Some(8)).iter().any(|entry| entry.hanja == '韓' && entry.total == 17));
        assert!(by_total_strokes(17).iter().any(|entry| entry.hanja == '韓'));
        assert_eq!(meaning('韓'), Some("나라 이름 한, 한나라 한"));
        assert!(by_meaning("나라 이름", 50).iter().any(|(hanja, _)| *hanja == '韓'));
        assert!(by_meaning("  ", 50).is_empty());
        assert!(words("한국").contains(&"韓國"));
        let (length, hangul, written) = word_ending("우리 대한민국").unwrap();
        assert_eq!((length, hangul), ("대한민국".len(), "대한민국"));
        assert!(written.contains(&"大韓民國"));
        assert_eq!(word_ending("가"), None, "one syllable is the single-character table's job");
    }
}
