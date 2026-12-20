//! The layouts of `own_keyboard` beyond Hangul, QWERTY and Dvorak: Colemak, Russian, Greek and kana
//! keys, and sets of signs. Each is two rows of 47 characters in `own_keyboard`'s key order. Japanese
//! typed by its sound, the kana marks ゛ ゜ and Greek accents need more than one key and are put
//! together by [`Phonetic`].

pub(super) const COLEMAK: [&str; 2] = [
    "`1234567890-=qwfpgjluy;[]\\arstdhneio'zxcvbkm,./",
    "~!@#$%^&*()_+QWFPGJLUY:{}|ARSTDHNEIO\"ZXCVBKM<>?",
];
pub(super) const RUSSIAN: [&str; 2] = [
    "ё1234567890-=йцукенгшщзхъ\\фывапролджэячсмитьбю.",
    "Ё!\"№;%:?*()_+ЙЦУКЕНГШЩЗХЪ/ФЫВАПРОЛДЖЭЯЧСМИТЬБЮ,",
];
/// ΄ and ¨ wait for the vowel they go on.
pub(super) const GREEK: [&str; 2] = [
    "`1234567890-=;ςερτυθιοπ[]\\ασδφγηξκλ΄'ζχψωβνμ,./",
    "~!@#$%^&*()_+:΅ΕΡΤΥΘΙΟΠ{}|ΑΣΔΦΓΗΞΚΛ¨\"ΖΧΨΩΒΝΜ<>?",
];
/// The Japanese industrial layout's kana; a US keyboard has no key for ー and ろ, so they are on
/// Shift+- and `.
pub(super) const KANA: [&str; 2] = [
    "ろぬふあうえおやゆよわほへたていすかんなにらせ゛゜むちとしはきくまのりれけつさそひこみもねるめ",
    "ろぬふぁぅぇぉゃゅょをーへたてぃすヵんなにらせ゛「」ちとしはきくまのりれヶっさそひこみも、。・",
];
pub(super) const MATHS: [&str; 2] = [
    "¬½⅓⅔¼¾⅛±×÷≠≡≒∀∃∈∋∉⊂⊃⊆⊇∪∩∧∨αβγδεθλμπσω∫∬∮√∛∂∇≤≥∞",
    "≃≪≫∝∽∴∵∓⊕⊗≢≅≈⇒⇔⇐→←↔∅ℝℕℤℚℂ⊥ΓΔΘΛΞΠΣΦΨΩ∠∑∏∐∥∦′″‰°∖",
];
pub(super) const LINES: [&str; 2] = [
    "─│┌┐┘└├┬┤┴┼╌╎━┃┏┓┛┗┣┳┫┻╋╍╏═║╔╗╝╚╠╦╣╩╬╭╮╯╰╱╲╳▁▂▃",
    "┄┆┍┑┙┕┝┯┥┷┿┈┊┅┇┎┒┚┖┠┰┨┸╂┉┋╒╕╛╘╞╤╡╧╪█░▄▅▆▇▌▐▒▓■□",
];
pub(super) const CIRCLED: [&str; 2] = [
    "⓪①②③④⑤⑥⑦⑧⑨⑩⑪⑫ⓠⓦⓔⓡⓣⓨⓤⓘⓞⓟ⑬⑭⑮ⓐⓢⓓⓕⓖⓗⓙⓚⓛ⑯⑰ⓩⓧⓒⓥⓑⓝⓜ⑱⑲⑳",
    "㉠㉡㉢㉣㉤㉥㉦㉧㉨㉩㉪㉫㉬ⓆⓌⒺⓇⓉⓎⓊⒾⓄⓅ㉭㉮㉯ⒶⓈⒹⒻⒼⒽⒿⓀⓁ㉰㉱ⓏⓍⒸⓋⒷⓃⓂ㉲㉳㉴",
];
/// 위 첨자, and 아래 첨자 with Shift.
pub(super) const SCRIPTS: [&str; 2] = [
    "°¹²³⁴⁵⁶⁷⁸⁹⁰⁻⁼ªʷᵉʳᵗʸᵘⁱᵒᵖ⁽⁾™ᵃˢᵈᶠᵍʰʲᵏˡ⁺ºᶻˣᶜᵛᵇⁿᵐ′″‴",
    "℃₁₂₃₄₅₆₇₈₉₀₋₌ℓ℮ₑᵣₜᵧᵤᵢₒₚ₍₎℠ₐₛᵩᵪᵦₕⱼₖₗ₊ₔᵨₓ℉ᵥ№ₙₘ‰‱℡",
];

/// How a layout's keys make its characters.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Sound {
    /// Japanese from its Latin spelling, in hiragana or (true) katakana.
    Romaji(bool),
    Kana,
    Greek,
}

/// Japanese spellings before a vowel, and what they are with a, i, u, e and o. An empty text is a
/// spelling nobody uses.
const ROMAJI: &[(&str, [&str; 5])] = &[
    ("", ["あ", "い", "う", "え", "お"]), ("l", ["ぁ", "ぃ", "ぅ", "ぇ", "ぉ"]), ("x", ["ぁ", "ぃ", "ぅ", "ぇ", "ぉ"]),
    ("k", ["か", "き", "く", "け", "こ"]), ("c", ["か", "し", "く", "せ", "こ"]), ("ky", ["きゃ", "きぃ", "きゅ", "きぇ", "きょ"]),
    ("kw", ["くぁ", "くぃ", "くぅ", "くぇ", "くぉ"]), ("q", ["くぁ", "くぃ", "く", "くぇ", "くぉ"]),
    ("g", ["が", "ぎ", "ぐ", "げ", "ご"]), ("gy", ["ぎゃ", "ぎぃ", "ぎゅ", "ぎぇ", "ぎょ"]), ("gw", ["ぐぁ", "ぐぃ", "ぐぅ", "ぐぇ", "ぐぉ"]),
    ("s", ["さ", "し", "す", "せ", "そ"]), ("sy", ["しゃ", "しぃ", "しゅ", "しぇ", "しょ"]), ("sh", ["しゃ", "し", "しゅ", "しぇ", "しょ"]),
    ("z", ["ざ", "じ", "ず", "ぜ", "ぞ"]), ("zy", ["じゃ", "じぃ", "じゅ", "じぇ", "じょ"]), ("j", ["じゃ", "じ", "じゅ", "じぇ", "じょ"]),
    ("jy", ["じゃ", "じぃ", "じゅ", "じぇ", "じょ"]),
    ("t", ["た", "ち", "つ", "て", "と"]), ("ty", ["ちゃ", "ちぃ", "ちゅ", "ちぇ", "ちょ"]), ("ch", ["ちゃ", "ち", "ちゅ", "ちぇ", "ちょ"]),
    ("cy", ["ちゃ", "ちぃ", "ちゅ", "ちぇ", "ちょ"]), ("ts", ["つぁ", "つぃ", "つ", "つぇ", "つぉ"]), ("th", ["てゃ", "てぃ", "てゅ", "てぇ", "てょ"]),
    ("tw", ["とぁ", "とぃ", "とぅ", "とぇ", "とぉ"]), ("lt", ["", "", "っ", "", ""]), ("xt", ["", "", "っ", "", ""]),
    ("d", ["だ", "ぢ", "づ", "で", "ど"]), ("dy", ["ぢゃ", "ぢぃ", "ぢゅ", "ぢぇ", "ぢょ"]), ("dh", ["でゃ", "でぃ", "でゅ", "でぇ", "でょ"]),
    ("dw", ["どぁ", "どぃ", "どぅ", "どぇ", "どぉ"]),
    ("n", ["な", "に", "ぬ", "ね", "の"]), ("ny", ["にゃ", "にぃ", "にゅ", "にぇ", "にょ"]),
    ("h", ["は", "ひ", "ふ", "へ", "ほ"]), ("hy", ["ひゃ", "ひぃ", "ひゅ", "ひぇ", "ひょ"]), ("f", ["ふぁ", "ふぃ", "ふ", "ふぇ", "ふぉ"]),
    ("fy", ["ふゃ", "ふぃ", "ふゅ", "ふぇ", "ふょ"]),
    ("b", ["ば", "び", "ぶ", "べ", "ぼ"]), ("by", ["びゃ", "びぃ", "びゅ", "びぇ", "びょ"]), ("v", ["ゔぁ", "ゔぃ", "ゔ", "ゔぇ", "ゔぉ"]),
    ("p", ["ぱ", "ぴ", "ぷ", "ぺ", "ぽ"]), ("py", ["ぴゃ", "ぴぃ", "ぴゅ", "ぴぇ", "ぴょ"]),
    ("m", ["ま", "み", "む", "め", "も"]), ("my", ["みゃ", "みぃ", "みゅ", "みぇ", "みょ"]),
    ("y", ["や", "い", "ゆ", "いぇ", "よ"]), ("ly", ["ゃ", "ぃ", "ゅ", "ぇ", "ょ"]), ("xy", ["ゃ", "ぃ", "ゅ", "ぇ", "ょ"]),
    ("r", ["ら", "り", "る", "れ", "ろ"]), ("ry", ["りゃ", "りぃ", "りゅ", "りぇ", "りょ"]),
    ("w", ["わ", "うぃ", "う", "うぇ", "を"]), ("lw", ["ゎ", "", "", "", ""]), ("xw", ["ゎ", "", "", "", ""]), ("wy", ["", "ゐ", "", "ゑ", ""]),
];

const VOWELS: &str = "aiueo";

/// The kana `spelling` is, when it is a whole syllable.
fn syllable(spelling: &str) -> Option<&'static str> {
    if matches!(spelling, "nn" | "n'" | "xn") {
        return Some("ん");
    }
    let (at, _) = spelling.char_indices().next_back()?;
    let vowel = VOWELS.find(&spelling[at..])?;
    ROMAJI.iter().find(|(before, _)| *before == &spelling[..at]).map(|(_, kana)| kana[vowel]).filter(|kana| !kana.is_empty())
}

/// Whether more keys could make `spelling` a syllable.
fn starts_syllable(spelling: &str) -> bool {
    spelling == "x" || ROMAJI.iter().any(|(before, _)| !before.is_empty() && before.starts_with(spelling))
}

fn katakana(text: &str) -> String {
    text.chars().map(|ch| match ch {
        'ぁ'..='ゖ' => char::from_u32(ch as u32 + 0x60).unwrap_or(ch),
        _ => ch,
    }).collect()
}

/// `kana` with ゛ or ゜ on it, when it can have one.
fn voiced(kana: char, mark: char) -> Option<char> {
    const PLAIN: &str = "かきくけこさしすせそたちつてとはひふへほう";
    const VOICED: &str = "がぎぐげござじずぜぞだぢづでどばびぶべぼゔ";
    let (from, to) = if mark == '゜' { ("はひふへほ", "ぱぴぷぺぽ") } else { (PLAIN, VOICED) };
    to.chars().nth(from.chars().position(|ch| ch == kana)?)
}

/// A Greek vowel with ΄, ¨ or ΅ on it.
fn accented(mark: char, vowel: char) -> Option<char> {
    let (from, to) = match mark {
        '΄' => ("αεηιουωΑΕΗΙΟΥΩ", "άέήίόύώΆΈΉΊΌΎΏ"),
        '¨' => ("ιυΙΥ", "ϊϋΪΫ"),
        '΅' => ("ιυ", "ΐΰ"),
        _ => return None,
    };
    to.chars().nth(from.chars().position(|ch| ch == vowel)?)
}

const MOST: usize = 4;

/// Keys pressed whose character is not settled yet.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Phonetic {
    waiting: [char; MOST],
    count: usize,
    katakana: bool,
}

impl Phonetic {
    pub(crate) fn is_empty(&self) -> bool {
        self.count == 0
    }

    /// The waiting keys, as they are shown at the caret.
    pub(crate) fn text(&self) -> String {
        self.waiting[..self.count].iter().collect()
    }

    fn wait(&mut self, text: &str) {
        self.count = 0;
        for ch in text.chars().take(MOST) {
            self.waiting[self.count] = ch;
            self.count += 1;
        }
    }

    /// Settles what waits as it is; a last n is ん.
    pub(crate) fn finish(&mut self) -> String {
        let text = self.text();
        self.count = 0;
        match text.as_str() {
            "n" if self.katakana => "ン".to_owned(),
            "n" => "ん".to_owned(),
            _ => text,
        }
    }

    /// Takes the last waiting key back; false when none waits.
    pub(crate) fn back(&mut self) -> bool {
        let waits = self.count > 0;
        self.count -= usize::from(waits);
        waits
    }

    /// Takes the character `typed` of the layout's key; returns what is settled by it.
    pub(crate) fn press(&mut self, sound: Sound, typed: char) -> String {
        match sound {
            Sound::Romaji(katakana) => {
                self.katakana = katakana;
                self.press_romaji(typed)
            }
            Sound::Kana => {
                let before = self.waiting[..self.count].first().copied();
                if let Some(both) = before.filter(|_| matches!(typed, '゛' | '゜')).and_then(|kana| voiced(kana, typed)) {
                    self.count = 0;
                    return both.to_string();
                }
                let done = self.finish();
                if voiced(typed, '゛').is_some() {
                    self.wait(&typed.to_string());
                    return done;
                }
                done + &typed.to_string()
            }
            Sound::Greek => {
                let before = self.waiting[..self.count].first().copied();
                if let Some(both) = before.and_then(|mark| accented(mark, typed)) {
                    self.count = 0;
                    return both.to_string();
                }
                let done = self.finish();
                if matches!(typed, '΄' | '¨' | '΅') {
                    self.wait(&typed.to_string());
                    return done;
                }
                done + &typed.to_string()
            }
        }
    }

    fn press_romaji(&mut self, typed: char) -> String {
        let key = typed.to_ascii_lowercase();
        let script = |text: &str, turned: bool| if turned { katakana(text) } else { text.to_owned() };
        let turned = self.katakana;
        if !key.is_ascii_lowercase() && !(key == '\'' && self.text() == "n") {
            let mark = match key {
                '-' => 'ー',
                '.' => '。',
                ',' => '、',
                '[' => '「',
                ']' => '」',
                '/' => '・',
                other => other,
            };
            return format!("{}{mark}", self.finish());
        }
        let mut spelling = self.text() + &key.to_string();
        let mut done = String::new();
        loop {
            if spelling.is_empty() || (syllable(&spelling).is_none() && starts_syllable(&spelling)) {
                self.wait(&spelling);
                return done;
            }
            if let Some(kana) = syllable(&spelling) {
                self.count = 0;
                return done + &script(kana, turned);
            }
            let first = spelling.remove(0);
            if first == 'n' {
                done.push_str(&script("ん", turned));
            } else if spelling.starts_with(first) && !VOWELS.contains(first) {
                done.push_str(&script("っ", turned));
            } else {
                done.push(first);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{CIRCLED, COLEMAK, GREEK, KANA, LINES, MATHS, Phonetic, RUSSIAN, SCRIPTS, Sound};

    fn typed(sound: Sound, keys: &str) -> String {
        let mut phonetic = Phonetic::default();
        let mut text: String = keys.chars().map(|key| phonetic.press(sound, key)).collect();
        text.push_str(&phonetic.finish());
        text
    }

    #[test]
    fn every_layout_has_a_character_for_each_key() {
        for layout in [COLEMAK, RUSSIAN, GREEK, KANA, MATHS, LINES, CIRCLED, SCRIPTS] {
            assert_eq!(layout.map(|row| row.chars().count()), [47, 47], "{}", layout[0]);
        }
    }

    #[test]
    fn japanese_is_typed_by_its_sound() {
        assert_eq!(typed(Sound::Romaji(false), "hiragana"), "ひらがな");
        assert_eq!(typed(Sound::Romaji(true), "katakana"), "カタカナ");
        assert_eq!(typed(Sound::Romaji(false), "datta"), "だった");
        assert_eq!(typed(Sound::Romaji(false), "kani"), "かに");
        assert_eq!(typed(Sound::Romaji(false), "kanni"), "かんい");
        assert_eq!(typed(Sound::Romaji(false), "kang"), "かんg");
        assert_eq!(typed(Sound::Romaji(false), "kango"), "かんご");
        assert_eq!(typed(Sound::Romaji(false), "kyouha,nihon."), "きょうは、にほん。");
        assert_eq!(typed(Sound::Romaji(true), "co-hi-"), "コーヒー");
        assert_eq!(typed(Sound::Romaji(false), "kon'ya"), "こんや");
        assert_eq!(typed(Sound::Romaji(false), "xtu"), "っ");
    }

    #[test]
    fn marks_go_on_the_kana_and_the_vowel_beside_them() {
        assert_eq!(typed(Sound::Kana, "か゛は゜な゛"), "がぱな゛");
        assert_eq!(typed(Sound::Greek, "καλημ΄ερα"), "καλημέρα");
        assert_eq!(typed(Sound::Greek, "΄π"), "΄π");
    }

    #[test]
    fn a_waiting_key_can_be_taken_back() {
        let mut phonetic = Phonetic::default();
        assert_eq!(phonetic.press(Sound::Romaji(false), 'k') + &phonetic.press(Sound::Romaji(false), 'y'), "");
        assert_eq!(phonetic.text(), "ky");
        assert!(phonetic.back());
        assert_eq!(phonetic.press(Sound::Romaji(false), 'a'), "か");
        assert!(!phonetic.back());
    }
}
