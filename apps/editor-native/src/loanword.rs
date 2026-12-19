//! 외래어 표기: how a foreign word may be written in Hangul, worked out from its spelling by the
//! rules of 외래어 표기법 (받침 ㄱㄴㄹㅁㅂㅅㅇ only, 파열음 without 된소리, short vowel + 무성 파열음 as a
//! 받침, 유성음 and 마찰음 with 으, final sh·ch·j as 시·치·지). Spelling does not tell every English
//! sound, so it gives a few readings to choose from or correct.

/// A consonant of the word: the Hangul initial it starts a syllable with and what it does at the
/// end of one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Consonant {
    initial: usize,
    end: End,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum End {
    /// Always a 받침 (종성 index).
    Final(usize),
    /// A 받침 after a short vowel when nothing or another consonant follows, else 으.
    Stop(usize),
    /// Its own syllable with this vowel (18 으, 20 이).
    Syllable(usize),
    /// ㄹ: a 받침, doubled between vowels.
    Liquid,
    /// Not written (r before a consonant or at the end).
    Silent,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Sound {
    C(Consonant),
    /// Medials in order (에이 is two) and whether the vowel is short.
    V(&'static [usize], bool),
}

const fn c(initial: usize, end: End) -> Sound {
    Sound::C(Consonant { initial, end })
}

// Initial indexes: ㄱ0 ㄴ2 ㄷ3 ㄹ5 ㅁ6 ㅂ7 ㅅ9 ㅇ11 ㅈ12 ㅊ14 ㅋ15 ㅌ16 ㅍ17 ㅎ18.
const K: Sound = c(15, End::Stop(1));
const T: Sound = c(16, End::Stop(19));
const P: Sound = c(17, End::Stop(17));
const G: Sound = c(0, End::Syllable(18));
const D: Sound = c(3, End::Syllable(18));
const B: Sound = c(7, End::Syllable(18));
const S: Sound = c(9, End::Syllable(18));
const Z: Sound = c(12, End::Syllable(18));
const F: Sound = c(17, End::Syllable(18));
const V: Sound = c(7, End::Syllable(18));
const J: Sound = c(12, End::Syllable(20));
const CH: Sound = c(14, End::Syllable(20));
const SH: Sound = c(9, End::Syllable(20));
const M: Sound = c(6, End::Final(16));
const N: Sound = c(2, End::Final(4));
const NG: Sound = c(11, End::Final(21));
const L: Sound = c(5, End::Liquid);
const R: Sound = c(5, End::Silent);
const H: Sound = c(18, End::Silent);

// Medial indexes: ㅏ0 ㅐ1 ㅑ2 ㅓ4 ㅔ5 ㅕ6 ㅗ8 ㅘ9 ㅛ12 ㅜ13 ㅝ14 ㅞ15 ㅟ16 ㅠ17 ㅡ18 ㅣ20.

/// Letter groups and their sounds in English, the longest first.
const ENGLISH: &[(&str, &[Sound])] = &[
    ("tion", &[SH, Sound::V(&[4], true), N]), ("sion", &[SH, Sound::V(&[4], true), N]), ("ture", &[CH, Sound::V(&[4], false)]),
    ("igh", &[Sound::V(&[0, 20], false)]), ("tch", &[CH]), ("sch", &[S, K]), ("dge", &[J]), ("que", &[K]), ("eau", &[Sound::V(&[8], false)]),
    ("air", &[Sound::V(&[5, 4], false)]), ("ear", &[Sound::V(&[20, 4], false)]), ("eer", &[Sound::V(&[20, 4], false)]),
    ("our", &[Sound::V(&[0, 13, 4], false)]), ("oor", &[Sound::V(&[8, 4], false)]), ("ire", &[Sound::V(&[0, 20, 4], false)]),
    ("sh", &[SH]), ("ch", &[CH]), ("th", &[S]), ("ph", &[F]), ("ck", &[K]), ("ng", &[NG]), ("gh", &[]), ("kn", &[N]), ("wr", &[R]),
    ("qu", &[K, Sound::V(&[13], true)]), ("wh", &[]),
    ("ai", &[Sound::V(&[5, 20], false)]), ("ay", &[Sound::V(&[5, 20], false)]), ("ee", &[Sound::V(&[20], false)]), ("ea", &[Sound::V(&[20], false)]),
    ("oo", &[Sound::V(&[13], false)]), ("oa", &[Sound::V(&[8], false)]), ("ou", &[Sound::V(&[0, 13], false)]), ("ow", &[Sound::V(&[0, 13], false)]),
    ("au", &[Sound::V(&[8], false)]), ("aw", &[Sound::V(&[8], false)]), ("oi", &[Sound::V(&[8, 20], false)]), ("oy", &[Sound::V(&[8, 20], false)]),
    ("ew", &[Sound::V(&[17], false)]), ("ue", &[Sound::V(&[13], false)]), ("ie", &[Sound::V(&[20], false)]), ("ei", &[Sound::V(&[5, 20], false)]),
    ("ey", &[Sound::V(&[20], false)]), ("ar", &[Sound::V(&[0], false)]), ("er", &[Sound::V(&[4], false)]), ("ir", &[Sound::V(&[4], false)]),
    ("or", &[Sound::V(&[8], false)]), ("ur", &[Sound::V(&[4], false)]), ("x", &[K, S]),
];

fn is_vowel(ch: char) -> bool {
    matches!(ch, 'a' | 'e' | 'i' | 'o' | 'u')
}

/// One letter's consonant, with c and g soft before e, i and y.
fn letter(ch: char, next: Option<char>) -> Option<Sound> {
    let soft = matches!(next, Some('e' | 'i' | 'y'));
    Some(match ch {
        'b' => B,
        'c' if soft => S,
        'c' | 'k' | 'q' => K,
        'd' => D,
        'f' => F,
        'g' if soft => J,
        'g' => G,
        'h' => H,
        'j' => J,
        'l' => L,
        'm' => M,
        'n' => N,
        'p' => P,
        'r' => R,
        's' => S,
        't' => T,
        'v' => V,
        'z' => Z,
        _ => return None,
    })
}

/// The vowels a w or a y before `medial` makes: 와, 야….
fn glided(glide: char, medial: usize) -> usize {
    match (glide, medial) {
        ('w', 0) => 9,
        ('w', 1 | 5) => 15,
        ('w', 4 | 8) => 14,
        ('w', 20) => 16,
        ('y', 0) => 2,
        ('y', 4) => 6,
        ('y', 5) => 7,
        ('y', 8) => 12,
        ('y', 13) => 17,
        (_, medial) => medial,
    }
}

/// The medials a glide before `medials` gives, kept apart from the tables' static slices.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Part {
    C(Consonant),
    V(Vec<usize>, bool),
}

fn english(word: &str, open_a: bool) -> Vec<Part> {
    let chars: Vec<char> = word.chars().collect();
    let mut parts: Vec<Part> = Vec::new();
    let mut glide: Option<char> = None;
    let mut at = 0;
    let push = |parts: &mut Vec<Part>, glide: &mut Option<char>, sound: Sound| match sound {
        Sound::C(consonant) => parts.push(Part::C(consonant)),
        Sound::V(medials, short) => {
            let mut medials = medials.to_vec();
            if let (Some(glide), Some(first)) = (glide.take(), medials.first_mut()) {
                *first = glided(glide, *first);
            }
            parts.push(Part::V(medials, short));
        }
    };
    while at < chars.len() {
        let rest: String = chars[at..].iter().collect();
        let ch = chars[at];
        let next = chars.get(at + 1).copied();
        // A w or y before a vowel glides into it.
        if matches!(ch, 'w' | 'y') && next.is_some_and(is_vowel) {
            glide = Some(ch);
            at += 1;
            continue;
        }
        if rest.starts_with("wh") {
            glide = Some('w');
            at += 2;
            continue;
        }
        // A vowel, one consonant and a last e: the vowel says its name (cake, time, home, cube).
        let long = is_vowel(ch) && chars.len() == at + 3 && chars[at + 2] == 'e' && next.is_some_and(|next| !is_vowel(next) && !matches!(next, 'w' | 'y' | 'x'));
        if long {
            let medials: &'static [usize] = match ch {
                'a' => &[5, 20],
                'i' => &[0, 20],
                'o' => &[8],
                'u' => &[17],
                _ => &[20],
            };
            push(&mut parts, &mut glide, Sound::V(medials, false));
            if let Some(consonant) = next.and_then(|next| letter(next, Some('e'))) {
                push(&mut parts, &mut glide, consonant);
            }
            break;
        }
        // ng before a vowel keeps its g (finger), and r-vowels before a vowel their r (era).
        let group = ENGLISH.iter().find(|(spelling, _)| {
            rest.starts_with(spelling) && {
                let after = chars.get(at + spelling.chars().count()).copied();
                !(spelling.ends_with('r') && spelling.len() == 2 && after.is_some_and(is_vowel)) && !(*spelling == "ng" && after.is_some_and(is_vowel))
            }
        });
        if let Some((spelling, sounds)) = group {
            for sound in *sounds {
                push(&mut parts, &mut glide, *sound);
            }
            at += spelling.chars().count();
            continue;
        }
        let last = at + 1 == chars.len();
        match ch {
            // A last e after a consonant is silent, unless it is the word's only vowel.
            'e' if last && at > 0 && parts.iter().any(|part| matches!(part, Part::V(..))) => {}
            'a' => push(&mut parts, &mut glide, Sound::V(if open_a || last { &[0] } else { &[1] }, true)),
            'e' => push(&mut parts, &mut glide, Sound::V(&[5], true)),
            'i' => push(&mut parts, &mut glide, Sound::V(&[20], true)),
            'o' => push(&mut parts, &mut glide, Sound::V(&[8], true)),
            'u' => push(&mut parts, &mut glide, Sound::V(if open_a || last { &[13] } else { &[4] }, true)),
            'y' => {
                let only = !parts.iter().any(|part| matches!(part, Part::V(..)));
                push(&mut parts, &mut glide, Sound::V(if only { &[0, 20] } else { &[20] }, false));
            }
            'w' => push(&mut parts, &mut glide, Sound::V(&[13], false)),
            _ => {
                // A doubled letter sounds once.
                if next == Some(ch) {
                    at += 1;
                }
                if let Some(sound) = letter(ch, chars.get(at + 1).copied()) {
                    push(&mut parts, &mut glide, sound);
                }
            }
        }
        at += 1;
    }
    parts
}

fn syllable(initial: usize, medial: usize, last: usize) -> char {
    char::from_u32((0xAC00 + initial * 588 + medial * 28 + last) as u32).unwrap_or(' ')
}

/// Puts the sounds together as syllables.
fn written(parts: &[Part]) -> String {
    let mut out: Vec<(usize, usize, usize)> = Vec::new();
    // A consonant waiting for its vowel.
    let mut waiting: Option<usize> = None;
    let mut short = false;
    for (index, part) in parts.iter().enumerate() {
        match part {
            Part::V(medials, is_short) => {
                for (order, medial) in medials.iter().enumerate() {
                    out.push((if order == 0 { waiting.take().unwrap_or(11) } else { 11 }, *medial, 0));
                }
                short = *is_short;
            }
            Part::C(consonant) => {
                let next = parts.get(index + 1);
                let open = out.last().is_some_and(|last| last.2 == 0) && index > 0;
                let after_vowel = matches!(parts.get(index.wrapping_sub(1)), Some(Part::V(..)));
                match (consonant.end, next) {
                    // ㄹ between vowels is doubled (컬러).
                    (End::Liquid, Some(Part::V(..))) => {
                        if let Some(last) = out.last_mut().filter(|_| open && after_vowel) {
                            last.2 = 8;
                        }
                        waiting = Some(5);
                    }
                    (End::Final(21), Some(Part::V(..))) => {
                        if let Some(last) = out.last_mut().filter(|_| open) {
                            last.2 = 21;
                        }
                        waiting = Some(0);
                    }
                    (_, Some(Part::V(..))) => waiting = Some(consonant.initial),
                    (End::Final(last), _) => match out.last_mut().filter(|_| open && after_vowel) {
                        Some(syllable) => syllable.2 = last,
                        None => out.push((consonant.initial, 18, 0)),
                    },
                    (End::Liquid, _) => match out.last_mut().filter(|_| open && after_vowel) {
                        Some(syllable) => syllable.2 = 8,
                        None => out.push((5, 18, 0)),
                    },
                    (End::Stop(last), next) => {
                        // Before l, r, m and n, and after a long vowel or a consonant, 으.
                        let sonorant = matches!(next, Some(Part::C(next)) if matches!(next.end, End::Liquid | End::Silent | End::Final(_)));
                        match out.last_mut().filter(|_| open && after_vowel && short && !sonorant) {
                            Some(syllable) => syllable.2 = last,
                            None => out.push((consonant.initial, 18, 0)),
                        }
                    }
                    (End::Syllable(medial), _) => out.push((consonant.initial, medial, 0)),
                    (End::Silent, _) => {
                        // r after another consonant and before one (none in English) stays out too.
                    }
                }
                // l after a consonant and before a vowel doubles onto its syllable (플러스).
                if matches!(next, Some(Part::C(next)) if next.end == End::Liquid) && matches!(parts.get(index + 2), Some(Part::V(..))) {
                    if let Some(last) = out.last_mut().filter(|last| last.2 == 0 && last.1 == 18) {
                        last.2 = 8;
                    }
                }
            }
        }
    }
    out.into_iter().map(|(initial, medial, last)| syllable(initial, medial, last)).collect()
}

/// Katakana and hiragana syllables by 일본어의 가나와 한글 대조표: (at a word's start, inside).
fn kana(ch: char) -> Option<(&'static str, &'static str)> {
    let code = u32::from(ch);
    let ch = if (0x3041..=0x3096).contains(&code) { char::from_u32(code + 0x60)? } else { ch };
    Some(match ch {
        'ア' => ("아", "아"), 'イ' => ("이", "이"), 'ウ' => ("우", "우"), 'エ' => ("에", "에"), 'オ' => ("오", "오"),
        'カ' => ("가", "카"), 'キ' => ("기", "키"), 'ク' => ("구", "쿠"), 'ケ' => ("게", "케"), 'コ' => ("고", "코"),
        'サ' => ("사", "사"), 'シ' => ("시", "시"), 'ス' => ("스", "스"), 'セ' => ("세", "세"), 'ソ' => ("소", "소"),
        'タ' => ("다", "타"), 'チ' => ("지", "치"), 'ツ' => ("쓰", "쓰"), 'テ' => ("데", "테"), 'ト' => ("도", "토"),
        'ナ' => ("나", "나"), 'ニ' => ("니", "니"), 'ヌ' => ("누", "누"), 'ネ' => ("네", "네"), 'ノ' => ("노", "노"),
        'ハ' => ("하", "하"), 'ヒ' => ("히", "히"), 'フ' => ("후", "후"), 'ヘ' => ("헤", "헤"), 'ホ' => ("호", "호"),
        'マ' => ("마", "마"), 'ミ' => ("미", "미"), 'ム' => ("무", "무"), 'メ' => ("메", "메"), 'モ' => ("모", "모"),
        'ヤ' => ("야", "야"), 'ユ' => ("유", "유"), 'ヨ' => ("요", "요"),
        'ラ' => ("라", "라"), 'リ' => ("리", "리"), 'ル' => ("루", "루"), 'レ' => ("레", "레"), 'ロ' => ("로", "로"),
        'ワ' => ("와", "와"), 'ヲ' => ("오", "오"),
        'ガ' => ("가", "가"), 'ギ' => ("기", "기"), 'グ' => ("구", "구"), 'ゲ' => ("게", "게"), 'ゴ' => ("고", "고"),
        'ザ' => ("자", "자"), 'ジ' | 'ヂ' => ("지", "지"), 'ズ' | 'ヅ' => ("즈", "즈"), 'ゼ' => ("제", "제"), 'ゾ' => ("조", "조"),
        'ダ' => ("다", "다"), 'デ' => ("데", "데"), 'ド' => ("도", "도"),
        'バ' => ("바", "바"), 'ビ' => ("비", "비"), 'ブ' => ("부", "부"), 'ベ' => ("베", "베"), 'ボ' => ("보", "보"),
        'パ' => ("파", "파"), 'ピ' => ("피", "피"), 'プ' => ("푸", "푸"), 'ペ' => ("페", "페"), 'ポ' => ("포", "포"),
        _ => return None,
    })
}

fn medial_of(ch: char) -> Option<(usize, usize, usize)> {
    let code = u32::from(ch).checked_sub(0xAC00).filter(|code| *code < 11172)? as usize;
    Some((code / 588, code % 588 / 28, code % 28))
}

/// Japanese kana in Hangul: 促音 is ㅅ, 撥音 is ㄴ, and a long vowel is not written.
fn japanese(word: &str) -> Option<String> {
    let mut out: Vec<char> = Vec::new();
    let close = |out: &mut Vec<char>, last: usize| {
        if let Some((initial, medial, 0)) = out.last().copied().and_then(medial_of) {
            out.pop();
            out.push(syllable(initial, medial, last));
        }
    };
    for (index, ch) in word.chars().enumerate() {
        match ch {
            'ー' => {}
            'ッ' | 'っ' => close(&mut out, 19),
            'ン' | 'ん' => close(&mut out, 4),
            'ャ' | 'ゃ' | 'ュ' | 'ゅ' | 'ョ' | 'ょ' => {
                // キャ is 캬, シャ 샤, チャ 차 and ジャ 자.
                let (initial, _, _) = out.pop().and_then(medial_of)?;
                let hard = matches!(initial, 12 | 14);
                let medial = match ch {
                    'ャ' | 'ゃ' => if hard { 0 } else { 2 },
                    'ュ' | 'ゅ' => if hard { 13 } else { 17 },
                    _ => if hard { 8 } else { 12 },
                };
                out.push(syllable(initial, medial, 0));
            }
            ch => {
                let (first, inside) = kana(ch)?;
                out.extend(if index == 0 { first } else { inside }.chars());
            }
        }
    }
    (!out.is_empty()).then(|| out.into_iter().collect())
}

/// Readings of one word, the likeliest first.
fn word_readings(word: &str) -> Vec<String> {
    if let Some(reading) = japanese(word) {
        return vec![reading];
    }
    // Letters with marks read as their plain ones.
    let plain: String = word.to_lowercase().chars().map(|ch| match ch {
        'à' | 'á' | 'â' | 'ã' | 'å' | 'ä' => 'a',
        'ç' => 's',
        'è' | 'é' | 'ê' | 'ë' => 'e',
        'ì' | 'í' | 'î' | 'ï' => 'i',
        'ñ' => 'n',
        'ò' | 'ó' | 'ô' | 'õ' | 'ö' | 'ø' => 'o',
        'ù' | 'ú' | 'û' | 'ü' => 'u',
        ch => ch,
    }).collect();
    if plain.is_empty() || !plain.chars().all(|ch| ch.is_ascii_lowercase() || ch == '\'') {
        return Vec::new();
    }
    let mut found = Vec::new();
    for open in [false, true] {
        let reading = written(&english(&plain, open));
        if !reading.is_empty() && !found.contains(&reading) {
            found.push(reading);
        }
    }
    found
}

/// Suggested Hangul spellings of `text` (one or more foreign words), the likeliest first.
pub(crate) fn suggestions(text: &str) -> Vec<String> {
    let words: Vec<(&str, Vec<String>)> = text.split_whitespace().map(|word| (word, word_readings(word))).collect();
    if words.iter().all(|(_, readings)| readings.is_empty()) {
        return Vec::new();
    }
    let mut found: Vec<String> = Vec::new();
    for choice in 0..2 {
        let joined = words.iter().map(|(word, readings)| {
            readings.get(choice).or(readings.last()).cloned().unwrap_or_else(|| (*word).to_owned())
        }).collect::<Vec<_>>().join(" ");
        if !found.contains(&joined) {
            found.push(joined);
        }
    }
    found
}

#[cfg(test)]
mod tests {
    use super::suggestions;

    #[test]
    fn spellings_follow_the_rules_of_loanwords() {
        for (word, hangul) in [
            ("book", "부크"), ("cat", "캣"), ("plus", "플러스"), ("color", "콜로"), ("cake", "케이크"), ("bus", "버스"), ("dish", "디시"),
            ("pen", "펜"), ("king", "킹"), ("カメラ", "가메라"), ("ロッテ", "롯테"),
        ] {
            assert!(suggestions(word).contains(&hangul.to_owned()), "{word}: {:?}", suggestions(word));
        }
        assert!(suggestions("한글").is_empty());
    }
}
