//! 로마자로 바꾸기: Hangul text in the Revised Romanization of Korean (국어의 로마자 표기법),
//! syllable by syllable, with the common sound changes between syllables: a final consonant
//! carried into a following ㅇ, nasalisation before ㄴ/ㅁ, and ㄹ after ㄴ or ㄹ.
//! Characters other than Hangul syllables are kept as they are.

const INITIALS: [&str; 19] = ["g", "kk", "n", "d", "tt", "r", "m", "b", "pp", "s", "ss", "", "j", "jj", "ch", "k", "t", "p", "h"];
const MEDIALS: [&str; 21] = [
    "a", "ae", "ya", "yae", "eo", "e", "yeo", "ye", "o", "wa", "wae", "oe", "yo", "u", "wo", "we", "wi", "yu", "eu", "ui", "i",
];
/// Final consonants as pronounced at the end of a word, by 종성 index (0 = none).
const FINALS: [&str; 28] = [
    "", "k", "k", "k", "n", "n", "n", "t", "l", "k", "m", "l", "l", "l", "p", "l", "m", "p", "p", "t", "t", "ng", "t", "t", "k", "t", "p", "t",
];
/// A final consonant carried over to start the next syllable when that begins with ㅇ.
const CARRIED: [&str; 28] = [
    "", "g", "kk", "ks", "n", "nj", "nh", "d", "r", "lg", "lm", "lb", "ls", "lt", "lp", "lh", "m", "b", "ps", "s", "ss", "ng", "j", "ch", "k", "t", "p", "h",
];

struct Syllable {
    initial: usize,
    medial: usize,
    last: usize,
}

fn decompose(ch: char) -> Option<Syllable> {
    let code = u32::from(ch).checked_sub(0xAC00).filter(|code| *code < 11172)? as usize;
    Some(Syllable { initial: code / 588, medial: (code % 588) / 28, last: code % 28 })
}

/// Romanizes `text`; a run of syllables starts with a capital letter when `capitalize` is set.
pub(crate) fn romanize(text: &str, capitalize: bool) -> String {
    let chars: Vec<char> = text.chars().collect();
    let mut out = String::new();
    let mut word_start = true;
    for (index, &ch) in chars.iter().enumerate() {
        let Some(syllable) = decompose(ch) else {
            out.push(ch);
            word_start = true;
            continue;
        };
        let previous = index.checked_sub(1).and_then(|before| decompose(chars[before]));
        let next = chars.get(index + 1).and_then(|after| decompose(*after));
        // The start of this syllable, given what the previous one ended with.
        let initial = match (&previous, syllable.initial) {
            // A final carried into ㅇ was already written by the previous syllable.
            (Some(before), 11) if before.last != 0 && before.last != 21 => String::new(),
            // ㄹ after ㄴ or ㄹ is l (신라 → silla, 별로 → byeollo).
            (Some(before), 5) if matches!(before.last, 4 | 8) => "l".to_owned(),
            // ㄹ after other finals is n (종로 → jongno).
            (Some(before), 5) if before.last != 0 => "n".to_owned(),
            _ => INITIALS[syllable.initial].to_owned(),
        };
        let last = match &next {
            // Carried into a following ㅇ (한국어 → hangugeo).
            Some(after) if after.initial == 11 && syllable.last != 0 && syllable.last != 21 => CARRIED[syllable.last].to_owned(),
            // Nasalisation before ㄴ or ㅁ (국물 → gungmul, 입니다 → imnida).
            Some(after) if matches!(after.initial, 2 | 6) => match FINALS[syllable.last] {
                "k" => "ng".to_owned(),
                "t" => "n".to_owned(),
                "p" => "m".to_owned(),
                other => other.to_owned(),
            },
            // ㄴ before ㄹ is l (신라 → silla).
            Some(after) if after.initial == 5 && syllable.last == 4 => "l".to_owned(),
            _ => FINALS[syllable.last].to_owned(),
        };
        let piece = format!("{initial}{}{last}", MEDIALS[syllable.medial]);
        if word_start && capitalize {
            let mut letters = piece.chars();
            if let Some(first) = letters.next() {
                out.extend(first.to_uppercase());
                out.push_str(letters.as_str());
            }
        } else {
            out.push_str(&piece);
        }
        word_start = false;
    }
    out
}

/// Whether `text` holds a Hangul syllable to romanize.
pub(crate) fn has_hangul(text: &str) -> bool {
    text.chars().any(|ch| decompose(ch).is_some())
}

/// 로마자로 바꾸기 with the user's 로마자 등록 list: a registered word takes its saved spelling,
/// the rest follows the rules.
pub(crate) fn romanize_registered(text: &str, registered: &[crate::phrases::Phrase]) -> String {
    let mut words: Vec<&crate::phrases::Phrase> = registered.iter().filter(|entry| !entry.short.is_empty()).collect();
    words.sort_by_key(|entry| std::cmp::Reverse(entry.short.len()));
    let (mut out, mut plain, mut rest) = (String::new(), String::new(), text);
    while let Some(ch) = rest.chars().next() {
        match words.iter().find(|entry| rest.starts_with(entry.short.as_str())) {
            Some(entry) => {
                out.push_str(&romanize(&plain, true));
                plain.clear();
                out.push_str(&entry.text);
                rest = &rest[entry.short.len()..];
            }
            None => {
                plain.push(ch);
                rest = &rest[ch.len_utf8()..];
            }
        }
    }
    out.push_str(&romanize(&plain, true));
    out
}

/// 글자 겹치기 with a circle: the enclosed form Unicode has for a number up to 50, one Latin
/// letter, a consonant ㄱ~ㅎ or a syllable 가~하.
pub(crate) fn enclosed(text: &str) -> Option<char> {
    if let Ok(number) = text.parse::<u32>() {
        return match number {
            0 => Some('\u{24EA}'),
            1..=20 => char::from_u32(0x2460 + number - 1),
            21..=35 => char::from_u32(0x3251 + number - 21),
            36..=50 => char::from_u32(0x32B1 + number - 36),
            _ => None,
        };
    }
    let mut chars = text.chars();
    let ch = chars.next()?;
    if chars.next().is_some() {
        return None;
    }
    const CONSONANTS: [char; 14] = ['ㄱ', 'ㄴ', 'ㄷ', 'ㄹ', 'ㅁ', 'ㅂ', 'ㅅ', 'ㅇ', 'ㅈ', 'ㅊ', 'ㅋ', 'ㅌ', 'ㅍ', 'ㅎ'];
    const SYLLABLES: [char; 14] = ['가', '나', '다', '라', '마', '바', '사', '아', '자', '차', '카', '타', '파', '하'];
    let at = |list: &[char; 14], base: u32| list.iter().position(|item| *item == ch).and_then(|index| char::from_u32(base + index as u32));
    match ch {
        'a'..='z' => char::from_u32(0x24D0 + (u32::from(ch) - u32::from('a'))),
        'A'..='Z' => char::from_u32(0x24B6 + (u32::from(ch) - u32::from('A'))),
        _ => at(&CONSONANTS, 0x3260).or_else(|| at(&SYLLABLES, 0x326E)),
    }
}

#[cfg(test)]
mod tests {
    use super::romanize;

    #[test]
    fn registered_words_keep_their_spelling_and_circles_are_found() {
        let registered = [crate::phrases::Phrase { short: "서울".to_owned(), text: "SEOUL".to_owned() }];
        assert_eq!(super::romanize_registered("서울 하늘", &registered), format!("SEOUL {}", romanize("하늘", true)));
        assert_eq!(super::romanize_registered("하늘", &[]), romanize("하늘", true));
        assert_eq!([super::enclosed("1"), super::enclosed("21"), super::enclosed("50"), super::enclosed("51")], [Some('①'), Some('㉑'), Some('㊿'), None]);
        assert_eq!([super::enclosed("a"), super::enclosed("B"), super::enclosed("ㄴ"), super::enclosed("다"), super::enclosed("ab")], [Some('ⓐ'), Some('Ⓑ'), Some('㉡'), Some('㉰'), None]);
    }

    #[test]
    fn revised_romanization_with_common_sound_changes() {
        assert_eq!(romanize("한국", false), "hanguk");
        assert_eq!(romanize("한국어", false), "hangugeo");
        assert_eq!(romanize("서울", true), "Seoul");
        assert_eq!(romanize("부산 광역시", true), "Busan Gwangyeoksi");
        assert_eq!(romanize("신라", false), "silla");
        assert_eq!(romanize("종로", false), "jongno");
        assert_eq!(romanize("국물", false), "gungmul");
        assert_eq!(romanize("입니다", false), "imnida");
        assert_eq!(romanize("ABC 가", false), "ABC ga");
    }
}
