//! Jueony's own 글자판 for 글자판 바꾸기: 두벌식 and 세벌식 (최종, 390) for Hangul, and QWERTY, Dvorak
//! and a 기호 글자판. They work from the key pressed, whatever the Windows input method is, and the
//! syllable being typed is put together here.

use std::cell::Cell;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum HangulLayout {
    TwoSet,
    ThreeSetFinal,
    ThreeSet390,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum LatinLayout {
    Qwerty,
    Dvorak,
    Symbols,
}

pub(crate) const HANGUL_LAYOUTS: [(HangulLayout, &str); 3] =
    [(HangulLayout::TwoSet, "두벌식"), (HangulLayout::ThreeSetFinal, "세벌식 최종"), (HangulLayout::ThreeSet390, "세벌식 390")];
pub(crate) const LATIN_LAYOUTS: [(LatinLayout, &str); 3] =
    [(LatinLayout::Qwerty, "쿼티(QWERTY)"), (LatinLayout::Dvorak, "드보락(Dvorak)"), (LatinLayout::Symbols, "기호")];

/// Which layouts are used; `on` off leaves typing to the Windows input method.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Choice {
    pub(crate) on: bool,
    pub(crate) hangul: usize,
    pub(crate) latin: usize,
}

const KEY: &str = "own-keyboard";

thread_local! {
    static CHOICE: Cell<Option<Choice>> = const { Cell::new(None) };
}

pub(crate) fn choice() -> Choice {
    CHOICE.get().unwrap_or_else(|| {
        let kept = crate::view_layout::value(KEY).unwrap_or_default();
        let parts: Vec<usize> = kept.split(',').filter_map(|part| part.trim().parse().ok()).collect();
        let choice = match parts.as_slice() {
            [on, hangul, latin] if *hangul < HANGUL_LAYOUTS.len() && *latin < LATIN_LAYOUTS.len() =>
                Choice { on: *on == 1, hangul: *hangul, latin: *latin },
            _ => Choice { on: false, hangul: 0, latin: 0 },
        };
        CHOICE.set(Some(choice));
        choice
    })
}

pub(crate) fn choose(choice: Choice) {
    CHOICE.set(Some(choice));
    crate::view_layout::set_value(KEY, &format!("{},{},{}", u8::from(choice.on), choice.hangul, choice.latin));
}

thread_local! {
    /// Whether the Hangul layout is the one typed with now.
    static HANGUL_MODE: Cell<bool> = const { Cell::new(true) };
}

pub(crate) fn hangul_mode() -> bool {
    HANGUL_MODE.get()
}

pub(crate) fn set_hangul_mode(on: bool) {
    HANGUL_MODE.set(on);
}

/// The name of the layout typed with now.
pub(crate) fn layout_name() -> String {
    let choice = choice();
    format!("Jueony {}", if hangul_mode() { HANGUL_LAYOUTS[choice.hangul].1 } else { LATIN_LAYOUTS[choice.latin].1 })
}

/// The character key `vk` shows in the layout typed with now.
pub(crate) fn key_face(vk: u16, shift: bool) -> Option<char> {
    let choice = choice();
    if !hangul_mode() {
        return latin(LATIN_LAYOUTS[choice.latin].0, vk, shift, false);
    }
    hangul(HANGUL_LAYOUTS[choice.hangul].0, vk, shift).map(|stroke| match stroke {
        Stroke::Consonant(face) | Stroke::Initial(face) | Stroke::Vowel(face) | Stroke::Final(face) | Stroke::Other(face) => face,
    })
}

/// What one key gives in a Hangul layout.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Stroke {
    /// 두벌식's consonant: the start or the end of a syllable by where it falls.
    Consonant(char),
    Initial(char),
    Vowel(char),
    Final(char),
    Other(char),
}

const QWERTY_PLAIN: &str = "`1234567890-=qwertyuiop[]\\asdfghjkl;'zxcvbnm,./";
const QWERTY_SHIFT: &str = "~!@#$%^&*()_+QWERTYUIOP{}|ASDFGHJKL:\"ZXCVBNM<>?";
const DVORAK_PLAIN: &str = "`1234567890[]',.pyfgcrl/=\\aoeuidhtns-;qjkxbmwvz";
const DVORAK_SHIFT: &str = "~!@#$%^&*(){}\"<>PYFGCRL?+|AOEUIDHTNS_:QJKXBMWVZ";
const SYMBOL_PLAIN: &str = "°①②③④⑤⑥⑦⑧⑨⑩─═○●◎□■◇◆△▲▽「」│☆★※§¶←→↑↓·′±×÷≠≤≥∞、。…";
const SYMBOL_SHIFT: &str = "～㉠㉡㉢㉣㉤㉥㉦㉧㉨㉩━║♀♂♠♤♥♡♣♧⊙▼『』┃☎☏¤†‡⇐⇒↔↕：″∴∵∫√∑∏∠《》？";

/// The keys in the order of the rows above, by virtual-key code.
const KEYS: [u16; 47] = [
    0xC0, 0x31, 0x32, 0x33, 0x34, 0x35, 0x36, 0x37, 0x38, 0x39, 0x30, 0xBD, 0xBB,
    0x51, 0x57, 0x45, 0x52, 0x54, 0x59, 0x55, 0x49, 0x4F, 0x50, 0xDB, 0xDD, 0xDC,
    0x41, 0x53, 0x44, 0x46, 0x47, 0x48, 0x4A, 0x4B, 0x4C, 0xBA, 0xDE,
    0x5A, 0x58, 0x43, 0x56, 0x42, 0x4E, 0x4D, 0xBC, 0xBE, 0xBF,
];

/// The character key `vk` types in `layout`; Caps Lock turns the case of letters.
pub(crate) fn latin(layout: LatinLayout, vk: u16, shift: bool, caps: bool) -> Option<char> {
    let place = KEYS.iter().position(|key| *key == vk)?;
    let (plain, shifted) = match layout {
        LatinLayout::Qwerty => (QWERTY_PLAIN, QWERTY_SHIFT),
        LatinLayout::Dvorak => (DVORAK_PLAIN, DVORAK_SHIFT),
        LatinLayout::Symbols => (SYMBOL_PLAIN, SYMBOL_SHIFT),
    };
    let typed = if shift { shifted } else { plain }.chars().nth(place)?;
    Some(if !caps || !typed.is_ascii_alphabetic() { typed }
        else if shift { typed.to_ascii_lowercase() } else { typed.to_ascii_uppercase() })
}

/// What key `vk` gives in a Hangul layout.
pub(crate) fn hangul(layout: HangulLayout, vk: u16, shift: bool) -> Option<Stroke> {
    let key = latin(LatinLayout::Qwerty, vk, shift, false)?;
    Some(match layout {
        HangulLayout::TwoSet => {
            let Some((plain, shifted)) = crate::keyboard_layout::dubeolsik(key) else { return Some(Stroke::Other(key)) };
            let jamo = if shift { shifted.unwrap_or(plain) } else { plain };
            if crate::keyboard_layout::is_vowel(jamo) { Stroke::Vowel(jamo) } else { Stroke::Consonant(jamo) }
        }
        HangulLayout::ThreeSetFinal => three_set(key, true),
        HangulLayout::ThreeSet390 => three_set(key, false),
    })
}

/// 세벌식: the parts both layouts share, then what each puts on the rest.
fn three_set(key: char, last: bool) -> Stroke {
    use Stroke::{Final as F, Initial as I, Other as O, Vowel as V};
    match key {
        'k' => I('ㄱ'), 'h' => I('ㄴ'), 'u' => I('ㄷ'), 'y' => I('ㄹ'), 'i' => I('ㅁ'), ';' => I('ㅂ'), 'n' => I('ㅅ'), 'j' => I('ㅇ'),
        'l' => I('ㅈ'), 'o' => I('ㅊ'), '0' => I('ㅋ'), '\'' => I('ㅌ'), 'p' => I('ㅍ'), 'm' => I('ㅎ'),
        'f' => V('ㅏ'), 'r' => V('ㅐ'), '6' => V('ㅑ'), 't' => V('ㅓ'), 'c' => V('ㅔ'), 'e' => V('ㅕ'), '7' => V('ㅖ'), 'v' | '/' => V('ㅗ'),
        '4' => V('ㅛ'), 'b' | '9' => V('ㅜ'), '5' => V('ㅠ'), 'g' => V('ㅡ'), '8' => V('ㅢ'), 'd' => V('ㅣ'),
        'x' => F('ㄱ'), 's' => F('ㄴ'), 'w' => F('ㄹ'), 'z' => F('ㅁ'), '3' => F('ㅂ'), 'q' => F('ㅅ'), '2' => F('ㅆ'), 'a' => F('ㅇ'), '1' => F('ㅎ'),
        'A' => F('ㄷ'), 'S' => F('ㄶ'), 'Q' => F('ㅍ'), 'W' => F('ㅌ'), 'X' => F('ㅄ'), 'Z' => F('ㅊ'),
        _ if last => match key {
            '!' => F('ㄲ'), '@' => F('ㄺ'), '#' => F('ㅈ'), '$' => F('ㄿ'), '%' => F('ㄾ'), 'C' => F('ㅋ'), 'D' => F('ㄼ'), 'E' => F('ㄵ'),
            'F' => F('ㄻ'), 'R' => F('ㅀ'), 'T' => F('ㄽ'), 'V' => F('ㄳ'), 'G' => V('ㅒ'),
            '"' => O('·'), '&' => O('“'), '(' => O('\''), ')' => O('~'), '*' => O('”'), '-' => O(')'), ':' => O('4'), '<' => O(','),
            '=' => O('>'), '>' => O('.'), '?' => O('!'), 'B' => O('?'), 'H' => O('0'), 'I' => O('7'), 'J' => O('1'), 'K' => O('2'),
            'L' => O('3'), 'M' => O('"'), 'N' => O('-'), 'O' => O('8'), 'P' => O('9'), 'U' => O('6'), 'Y' => O('5'), '[' => O('('),
            '\\' => O(':'), ']' => O('<'), '^' => O('='), '_' => O(';'), '`' => O('*'), '{' => O('%'), '|' => O('\\'), '}' => O('/'),
            '~' => O('※'), other => O(other),
        },
        _ => match key {
            '!' => F('ㅈ'), 'C' => F('ㄻ'), 'D' => F('ㄺ'), 'E' => F('ㅋ'), 'F' => F('ㄲ'), 'V' => F('ㅀ'), 'R' => V('ㅒ'),
            'B' => O('!'), 'G' => O('/'), 'H' => O('\''), 'I' => O('8'), 'J' => O('4'), 'K' => O('5'), 'L' => O('6'), 'M' => O('1'),
            'N' => O('0'), 'O' => O('9'), 'P' => O('>'), 'T' => O(';'), 'U' => O('7'), 'Y' => O('<'), '<' => O('2'), '>' => O('3'),
            other => O(other),
        },
    }
}

const INITIALS: &str = "ㄱㄲㄴㄷㄸㄹㅁㅂㅃㅅㅆㅇㅈㅉㅊㅋㅌㅍㅎ";
const VOWELS: &str = "ㅏㅐㅑㅒㅓㅔㅕㅖㅗㅘㅙㅚㅛㅜㅝㅞㅟㅠㅡㅢㅣ";
const FINALS: &str = "ㄱㄲㄳㄴㄵㄶㄷㄹㄺㄻㄼㄽㄾㄿㅀㅁㅂㅄㅅㅆㅇㅈㅊㅋㅌㅍㅎ";
/// Two parts typed one after the other and what they make.
const DOUBLE_INITIALS: [(char, char, char); 5] = [('ㄱ', 'ㄱ', 'ㄲ'), ('ㄷ', 'ㄷ', 'ㄸ'), ('ㅂ', 'ㅂ', 'ㅃ'), ('ㅅ', 'ㅅ', 'ㅆ'), ('ㅈ', 'ㅈ', 'ㅉ')];
const DOUBLE_VOWELS: [(char, char, char); 7] = [
    ('ㅗ', 'ㅏ', 'ㅘ'), ('ㅗ', 'ㅐ', 'ㅙ'), ('ㅗ', 'ㅣ', 'ㅚ'), ('ㅜ', 'ㅓ', 'ㅝ'), ('ㅜ', 'ㅔ', 'ㅞ'), ('ㅜ', 'ㅣ', 'ㅟ'), ('ㅡ', 'ㅣ', 'ㅢ'),
];
const DOUBLE_FINALS: [(char, char, char); 11] = [
    ('ㄱ', 'ㅅ', 'ㄳ'), ('ㄴ', 'ㅈ', 'ㄵ'), ('ㄴ', 'ㅎ', 'ㄶ'), ('ㄹ', 'ㄱ', 'ㄺ'), ('ㄹ', 'ㅁ', 'ㄻ'), ('ㄹ', 'ㅂ', 'ㄼ'), ('ㄹ', 'ㅅ', 'ㄽ'),
    ('ㄹ', 'ㅌ', 'ㄾ'), ('ㄹ', 'ㅍ', 'ㄿ'), ('ㄹ', 'ㅎ', 'ㅀ'), ('ㅂ', 'ㅅ', 'ㅄ'),
];

fn joined(table: &[(char, char, char)], first: char, second: char) -> Option<char> {
    table.iter().find(|(a, b, _)| (*a, *b) == (first, second)).map(|(_, _, both)| *both)
}

fn parted(table: &[(char, char, char)], both: char) -> Option<(char, char)> {
    table.iter().find(|(_, _, joined)| *joined == both).map(|(first, second, _)| (*first, *second))
}

/// The syllable being typed.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Composer {
    initial: Option<char>,
    vowel: Option<char>,
    last: Option<char>,
}

impl Composer {
    pub(crate) fn is_empty(&self) -> bool {
        *self == Self::default()
    }

    /// What has been typed of the syllable so far.
    pub(crate) fn text(&self) -> String {
        let place = |list: &str, jamo: char| list.chars().position(|listed| listed == jamo).map(|place| place as u32);
        if let (Some(initial), Some(vowel)) = (self.initial.and_then(|jamo| place(INITIALS, jamo)), self.vowel.and_then(|jamo| place(VOWELS, jamo))) {
            let last = self.last.and_then(|jamo| place(FINALS, jamo)).map_or(0, |place| place + 1);
            if let Some(syllable) = char::from_u32(0xAC00 + (initial * 21 + vowel) * 28 + last) {
                return syllable.to_string();
            }
        }
        [self.initial, self.vowel, self.last].into_iter().flatten().collect()
    }

    /// Ends the syllable and returns it.
    pub(crate) fn finish(&mut self) -> String {
        let text = self.text();
        *self = Self::default();
        text
    }

    /// Takes one key; returns what is finished by it.
    pub(crate) fn press(&mut self, stroke: Stroke) -> String {
        match stroke {
            Stroke::Other(other) => {
                let mut done = self.finish();
                done.push(other);
                done
            }
            Stroke::Consonant(jamo) => {
                if let (Some(_), Some(_)) = (self.initial, self.vowel) {
                    let ending = match self.last {
                        None => Some(jamo).filter(|jamo| FINALS.contains(*jamo)),
                        Some(last) => joined(&DOUBLE_FINALS, last, jamo),
                    };
                    if let Some(ending) = ending {
                        self.last = Some(ending);
                        return String::new();
                    }
                }
                let done = self.finish();
                self.initial = Some(jamo);
                done
            }
            Stroke::Initial(jamo) => {
                if self.vowel.is_none() && self.last.is_none() {
                    if let Some(both) = self.initial.and_then(|initial| joined(&DOUBLE_INITIALS, initial, jamo)) {
                        self.initial = Some(both);
                        return String::new();
                    }
                }
                let done = self.finish();
                self.initial = Some(jamo);
                done
            }
            Stroke::Vowel(jamo) => {
                // 두벌식: the consonant that ended the syllable starts the next one.
                if let Some(last) = self.last.filter(|_| self.moves_last()) {
                    let (stays, moves) = parted(&DOUBLE_FINALS, last).map_or((None, last), |(first, second)| (Some(first), second));
                    self.last = stays;
                    let done = self.finish();
                    (self.initial, self.vowel) = (Some(moves), Some(jamo));
                    return done;
                }
                if self.last.is_none() {
                    match self.vowel {
                        None => {
                            self.vowel = Some(jamo);
                            return String::new();
                        }
                        Some(vowel) => if let Some(both) = joined(&DOUBLE_VOWELS, vowel, jamo) {
                            self.vowel = Some(both);
                            return String::new();
                        },
                    }
                }
                let done = self.finish();
                self.vowel = Some(jamo);
                done
            }
            Stroke::Final(jamo) => {
                if self.initial.is_some() && self.vowel.is_some() {
                    let ending = match self.last {
                        None => Some(jamo),
                        Some(last) => joined(&DOUBLE_FINALS, last, jamo).or(if (last, jamo) == ('ㄱ', 'ㄱ') { Some('ㄲ') }
                            else if (last, jamo) == ('ㅅ', 'ㅅ') { Some('ㅆ') } else { None }),
                    };
                    if let Some(ending) = ending {
                        self.last = Some(ending);
                        return String::new();
                    }
                }
                let done = self.finish();
                self.last = Some(jamo);
                done
            }
        }
    }

    /// Whether a vowel takes the last consonant along: only in 두벌식, whose consonants are one set.
    fn moves_last(&self) -> bool {
        HANGUL_LAYOUTS[choice().hangul].0 == HangulLayout::TwoSet && self.initial.is_some() && self.vowel.is_some()
    }

    /// Takes the last key back; false when nothing was being typed.
    pub(crate) fn back(&mut self) -> bool {
        if let Some(last) = self.last {
            self.last = parted(&DOUBLE_FINALS, last).map(|(first, _)| first);
        } else if let Some(vowel) = self.vowel {
            self.vowel = parted(&DOUBLE_VOWELS, vowel).map(|(first, _)| first);
        } else if self.initial.is_some() {
            self.initial = None;
        } else {
            return false;
        }
        true
    }
}

/// The text `keys` (QWERTY letters) give in 두벌식, for putting right what was typed with 한/영 the
/// wrong way round.
pub(crate) fn two_set_text(keys: &str) -> String {
    let mut composer = Composer::default();
    let mut text = String::new();
    for key in keys.chars() {
        let shift = key.is_ascii_uppercase();
        let stroke = crate::keyboard_layout::dubeolsik(key).map_or(Stroke::Other(key), |(plain, shifted)| {
            let jamo = if shift { shifted.unwrap_or(plain) } else { plain };
            if crate::keyboard_layout::is_vowel(jamo) { Stroke::Vowel(jamo) } else { Stroke::Consonant(jamo) }
        });
        text.push_str(&composer.press_two_set(stroke));
    }
    text.push_str(&composer.finish());
    text
}

impl Composer {
    /// [`Composer::press`] for 두벌식 whatever layout is chosen.
    fn press_two_set(&mut self, stroke: Stroke) -> String {
        if let (Stroke::Vowel(jamo), Some(last), Some(_), Some(_)) = (stroke, self.last, self.initial, self.vowel) {
            let (stays, moves) = parted(&DOUBLE_FINALS, last).map_or((None, last), |(first, second)| (Some(first), second));
            self.last = stays;
            let done = self.finish();
            (self.initial, self.vowel) = (Some(moves), Some(jamo));
            return done;
        }
        self.press(stroke)
    }
}

/// The QWERTY letters that type `text` in 두벌식; none when it holds something else.
pub(crate) fn two_set_keys(text: &str) -> Option<String> {
    let mut keys = String::new();
    let mut add = |jamo: char| -> Option<()> {
        let parts = parted(&DOUBLE_FINALS, jamo).or_else(|| parted(&DOUBLE_VOWELS, jamo));
        for jamo in parts.map_or_else(|| vec![jamo], |(first, second)| vec![first, second]) {
            keys.push(('A'..='Z').find_map(|key| {
                let (plain, shifted) = crate::keyboard_layout::dubeolsik(key)?;
                if plain == jamo { Some(key.to_ascii_lowercase()) } else if shifted == Some(jamo) { Some(key) } else { None }
            })?);
        }
        Some(())
    };
    for ch in text.chars() {
        if ('가'..='힣').contains(&ch) {
            let index = ch as u32 - 0xAC00;
            add(INITIALS.chars().nth((index / 588) as usize)?)?;
            add(VOWELS.chars().nth((index % 588 / 28) as usize)?)?;
            if index % 28 != 0 {
                add(FINALS.chars().nth((index % 28 - 1) as usize)?)?;
            }
        } else if ('ㄱ'..='ㅣ').contains(&ch) {
            add(ch)?;
        } else {
            return None;
        }
    }
    Some(keys)
}
