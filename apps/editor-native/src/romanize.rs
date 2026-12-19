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
    "", "g", "kk", "ks", "n", "nj", "n", "d", "r", "lg", "lm", "lb", "ls", "lt", "lp", "r", "m", "b", "ps", "s", "ss", "ng", "j", "ch", "k", "t", "p", "",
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
            // ㄴ after ㄹ is l (별내 → byeollae).
            (Some(before), 2) if matches!(before.last, 8 | 13 | 15) => "l".to_owned(),
            // ㄱ, ㄷ and ㅈ after ㅎ are breathed (좋고 → joko, 놓다 → nota, 잡혀 stays with its ㅂ).
            (Some(before), 0) if matches!(before.last, 6 | 15 | 27) => "k".to_owned(),
            (Some(before), 3) if matches!(before.last, 6 | 15 | 27) => "t".to_owned(),
            (Some(before), 12) if matches!(before.last, 6 | 15 | 27) => "ch".to_owned(),
            // ㄹ after other finals is n (종로 → jongno).
            (Some(before), 5) if before.last != 0 => "n".to_owned(),
            _ => INITIALS[syllable.initial].to_owned(),
        };
        let last = match &next {
            // ㄷ and ㅌ before 이 become ㅈ and ㅊ (굳이 → guji, 같이 → gachi).
            Some(after) if after.initial == 11 && after.medial == 20 && syllable.last == 7 => "j".to_owned(),
            Some(after) if after.initial == 11 && after.medial == 20 && matches!(syllable.last, 13 | 25) => (if syllable.last == 25 { "ch" } else { "lch" }).to_owned(),
            // ㅎ before ㄱ, ㄷ and ㅈ is heard in the next syllable alone.
            Some(after) if matches!(after.initial, 0 | 3 | 12) && matches!(syllable.last, 6 | 15 | 27) => (match syllable.last { 6 => "n", 15 => "l", _ => "" }).to_owned(),
            // Carried into a following ㅇ (한국어 → hangugeo).
            Some(after) if after.initial == 11 && syllable.last != 0 && syllable.last != 21 => CARRIED[syllable.last].to_owned(),
            // Nasalisation before ㄴ or ㅁ (국물 → gungmul, 입니다 → imnida).
            Some(after) if matches!(after.initial, 2 | 5 | 6) && matches!(FINALS[syllable.last], "k" | "t" | "p") => match FINALS[syllable.last] {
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

/// 로마자로 바꾸기's 변환 설정.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Mode {
    /// 일반: as it is pronounced.
    #[default]
    General,
    /// 주소: the parts in English order, from the smallest, with 행정 구역 and 길 after a hyphen.
    Address,
    /// 사람 이름: 성, a blank and 이름, without the sound changes inside the name.
    Name,
    /// 한글 복원: letter for letter, so the Hangul can be read back.
    Restore,
}

/// The letters of 한글 복원 (국어의 로마자 표기법 제3장 제8항): ㄱ, ㄷ, ㅂ and ㄹ are always g, d, b, l.
const RESTORED_INITIALS: [&str; 19] = ["g", "kk", "n", "d", "tt", "l", "m", "b", "pp", "s", "ss", "", "j", "jj", "ch", "k", "t", "p", "h"];
const RESTORED_FINALS: [&str; 28] = [
    "", "g", "kk", "gs", "n", "nj", "nh", "d", "l", "lg", "lm", "lb", "ls", "lt", "lp", "lh", "m", "b", "bs", "s", "ss", "ng", "j", "ch", "k", "t", "p", "h",
];

fn capitalized(text: &str) -> String {
    let mut chars = text.chars();
    chars.next().map_or_else(String::new, |first| first.to_uppercase().chain(chars).collect())
}

/// 한글 복원: 없었습니다 is `eobs-eoss-seubnida`; ㅇ inside a word is marked by a hyphen.
fn restored(text: &str) -> String {
    let mut out = String::new();
    let mut inside = false;
    for ch in text.chars() {
        let Some(syllable) = decompose(ch) else {
            out.push(ch);
            inside = false;
            continue;
        };
        if inside && syllable.initial == 11 {
            out.push('-');
        }
        out.push_str(RESTORED_INITIALS[syllable.initial]);
        out.push_str(MEDIALS[syllable.medial]);
        out.push_str(RESTORED_FINALS[syllable.last]);
        inside = true;
    }
    out
}

/// Family names of two syllables.
const DOUBLE_SURNAMES: [&str; 12] = ["남궁", "황보", "제갈", "사공", "선우", "서문", "독고", "동방", "망절", "어금", "장곡", "강전"];

/// 사람 이름: `홍길동` is `Hong Gildong`. The sound changes between a name's syllables are not
/// written (제4항), so each syllable stands by itself.
fn person(word: &str) -> String {
    let chars: Vec<char> = word.chars().collect();
    let split = if chars.len() > 2 && DOUBLE_SURNAMES.iter().any(|surname| word.starts_with(surname)) { 2 } else { 1 };
    let spell = |part: &[char]| part.iter().map(|ch| romanize(&ch.to_string(), false)).collect::<String>();
    if chars.len() <= split {
        return capitalized(&spell(&chars));
    }
    format!("{} {}", capitalized(&spell(&chars[..split])), capitalized(&spell(&chars[split..])))
}

/// 행정 구역 and 길: the ending and how it is written after the name.
const ADDRESS_ENDINGS: [(&str, &str); 16] = [
    ("특별자치도", "-do"), ("특별자치시", "-si"), ("특별시", ""), ("광역시", ""), ("번길", "beon-gil"), ("대로", "-daero"), ("도", "-do"),
    ("시", "-si"), ("군", "-gun"), ("구", "-gu"), ("읍", "-eup"), ("면", "-myeon"), ("리", "-ri"), ("동", "-dong"), ("로", "-ro"), ("길", "-gil"),
];

fn all_digits(text: &str) -> bool {
    !text.is_empty() && text.chars().all(|ch| ch.is_ascii_digit())
}

/// `12`, `12-3` and `12번지`: a building's number.
fn building_number(word: &str) -> Option<&str> {
    let number = word.trim_end_matches("번지").trim_end_matches('호');
    (word.starts_with(|ch: char| ch.is_ascii_digit()) && !word.ends_with('호')
        && number.chars().all(|ch| ch.is_ascii_digit() || ch == '-')).then_some(number)
}

fn address_word(word: &str) -> String {
    let digits: String = word.chars().take_while(char::is_ascii_digit).collect();
    let rest = &word[digits.len()..];
    if !digits.is_empty() {
        match rest {
            "층" => return format!("{digits}F"),
            "호" => return format!("{digits}-ho"),
            "동" => return format!("{digits}-dong"),
            "가" => return format!("{digits}-ga"),
            "번길" => return format!("{digits}beon-gil"),
            _ => {}
        }
    }
    for (ending, written) in ADDRESS_ENDINGS {
        if let Some(name) = word.strip_suffix(ending).filter(|name| !name.is_empty()) {
            // 종로3가: the 가 after a 로 and its number.
            return format!("{}{written}", romanize(name, true));
        }
    }
    if let Some((road, number)) = word.strip_suffix('가').and_then(|rest| rest.split_at_checked(rest.trim_end_matches(|ch: char| ch.is_ascii_digit()).len())) {
        if !number.is_empty() && !road.is_empty() {
            return format!("{} {number}-ga", address_word(road));
        }
    }
    romanize(word, true)
}

/// An address from its largest part to its smallest, turned round as English writes it:
/// `경기도 성남시 분당구 대왕판교로 644번길 49` is
/// `49, Daewangpangyo-ro 644beon-gil, Bundang-gu, Seongnam-si, Gyeonggi-do`.
fn address(text: &str) -> String {
    let mut parts: Vec<String> = Vec::new();
    let mut postal = None;
    let words: Vec<&str> = text.split(|ch: char| ch.is_whitespace() || matches!(ch, ',' | '(' | ')')).filter(|word| !word.is_empty()).collect();
    let is_road = |word: &str| ["로", "길", "대로"].iter().any(|ending| word.ends_with(ending)) && word.chars().any(|ch| decompose(ch).is_some());
    for (index, word) in words.iter().enumerate() {
        // 우편 번호: five digits (or 우) at either end.
        let number = word.trim_start_matches('우');
        if postal.is_none() && all_digits(number) && number.len() == 5 && (index == 0 || index + 1 == words.len()) {
            postal = Some(number.to_owned());
            continue;
        }
        if let Some(number) = building_number(word) {
            parts.push(number.to_owned());
            continue;
        }
        let spelled = address_word(word);
        // 대왕판교로 644번길 is one road.
        let joins = index > 0 && is_road(words[index - 1]) && is_road(word) && word.starts_with(|ch: char| ch.is_ascii_digit());
        match parts.last_mut().filter(|_| joins) {
            Some(road) => {
                road.push(' ');
                road.push_str(&spelled);
            }
            None => parts.push(spelled),
        }
    }
    parts.reverse();
    parts.extend(postal);
    parts.join(", ")
}

/// A 로마자 등록 entry keeps its 로마자 변환 속성 after the spelling: `Hancom|2`; without one it
/// holds for every setting.
pub(crate) fn registered_parts(text: &str) -> (&str, Option<Mode>) {
    match text.rsplit_once('|') {
        Some((spelling, "1")) => (spelling, Some(Mode::General)),
        Some((spelling, "2")) => (spelling, Some(Mode::Address)),
        Some((spelling, "3")) => (spelling, Some(Mode::Name)),
        Some((spelling, "4")) => (spelling, Some(Mode::Restore)),
        _ => (text, None),
    }
}

pub(crate) fn registered_text(spelling: &str, mode: Option<Mode>) -> String {
    match mode {
        None => spelling.to_owned(),
        Some(Mode::General) => format!("{spelling}|1"),
        Some(Mode::Address) => format!("{spelling}|2"),
        Some(Mode::Name) => format!("{spelling}|3"),
        Some(Mode::Restore) => format!("{spelling}|4"),
    }
}

/// 로마자로 바꾸기: `text` line by line in `mode`, with the 로마자 등록 words of that mode spelled as
/// they were registered.
pub(crate) fn convert(text: &str, mode: Mode, registered: &[crate::phrases::Phrase]) -> String {
    let words: Vec<crate::phrases::Phrase> = registered.iter().filter_map(|entry| {
        let (spelling, kind) = registered_parts(&entry.text);
        kind.is_none_or(|kind| kind == mode).then(|| crate::phrases::Phrase { short: entry.short.clone(), text: spelling.to_owned() })
    }).collect();
    let exact = |word: &str| words.iter().find(|entry| entry.short == word).map(|entry| entry.text.clone());
    text.split('\n').map(|line| match mode {
        Mode::General => romanize_registered(line, &words),
        Mode::Name => line.split(' ').map(|word| exact(word).unwrap_or_else(|| if has_hangul(word) { person(word) } else { word.to_owned() })).collect::<Vec<_>>().join(" "),
        Mode::Restore => line.split(' ').map(|word| exact(word).unwrap_or_else(|| restored(word))).collect::<Vec<_>>().join(" "),
        Mode::Address => {
            // A registered word goes through untouched: it is no longer Hangul.
            let known = line.split(' ').map(|word| exact(word).map_or_else(|| word.to_owned(), |spelling| spelling.replace(' ', "\u{a0}"))).collect::<Vec<_>>().join(" ");
            address(&known).replace('\u{a0}', " ")
        }
    }).collect::<Vec<_>>().join("\n")
}

#[cfg(test)]
mod mode_tests {
    use super::{Mode, convert, romanize};

    #[test]
    fn each_setting_follows_its_rules() {
        assert_eq!(romanize("왕십리", true), "Wangsimni");
        assert_eq!(romanize("독립문", true), "Dongnimmun");
        assert_eq!(romanize("별내", true), "Byeollae");
        assert_eq!(romanize("같이", false), "gachi");
        assert_eq!(romanize("놓다", false), "nota");
        assert_eq!(convert("홍길동", Mode::Name, &[]), "Hong Gildong");
        assert_eq!(convert("남궁민수", Mode::Name, &[]), "Namgung Minsu");
        assert_eq!(convert("없었습니다", Mode::Restore, &[]), "eobs-eossseubnida");
        assert_eq!(
            convert("13493 경기도 성남시 분당구 대왕판교로 644번길 49 10층", Mode::Address, &[]),
            "10F, 49, Daewangpangyo-ro 644beon-gil, Bundang-gu, Seongnam-si, Gyeonggi-do, 13493",
        );
    }
}
