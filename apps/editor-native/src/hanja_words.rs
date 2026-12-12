//! 한자 단어 등록: the user's own Hangul → Hanja words, which 한자로 바꾸기 (F9) offers first.
//! Kept in Jueony's data folder as `hanja-words.tsv`: a `mode<TAB>n` line, then one
//! `한글<TAB>漢字` line per word.

/// 바꾸기 in 한자 단어 등록, in Hangul's order.
pub(crate) const MODE_WORD_ONCE: u8 = 0;
pub(crate) const MODE_SYLLABLES: u8 = 1;
pub(crate) const MODE_WORD_CONTINUOUS: u8 = 2;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct HanjaWords {
    /// 바꾸기: how 한자 단어 등록's 한자로 button converts, by registered words (once or continuously)
    /// or one syllable at a time.
    pub(crate) mode: u8,
    pub(crate) words: Vec<(String, String)>,
}

impl Default for HanjaWords {
    fn default() -> Self {
        // Hangul starts with 한 글자씩 연속 바꾸기.
        Self { mode: MODE_SYLLABLES, words: Vec::new() }
    }
}

fn file() -> Option<std::path::PathBuf> {
    crate::phrases::named_file("hanja-words.tsv")
}

/// The saved words and mode; the defaults when there is no file yet.
pub(crate) fn load() -> HanjaWords {
    file().and_then(|path| std::fs::read_to_string(path).ok()).map_or_else(HanjaWords::default, |text| parse(&text))
}

pub(crate) fn save(words: &HanjaWords) -> std::io::Result<()> {
    let path = file().ok_or_else(|| std::io::Error::other("no data folder"))?;
    std::fs::write(path, render(words))
}

pub(crate) fn parse(text: &str) -> HanjaWords {
    let mut parsed = HanjaWords::default();
    for line in text.lines() {
        let Some((first, second)) = line.split_once('\t') else { continue };
        if first == "mode" {
            if let Ok(mode) = second.trim().parse::<u8>() {
                if mode <= MODE_WORD_CONTINUOUS {
                    parsed.mode = mode;
                }
            }
        } else if valid_pair(first, second) {
            parsed.add(first, second);
        }
    }
    parsed
}

pub(crate) fn render(words: &HanjaWords) -> String {
    let mut text = format!("mode\t{}\n", words.mode);
    for (hangul, hanja) in &words.words {
        text.push_str(&format!("{hangul}\t{hanja}\n"));
    }
    text
}

/// A word to register: Hangul syllables, and as many characters again of which at least one is
/// a Hanja and each is either that Hanja or the same syllable.
pub(crate) fn valid_pair(hangul: &str, hanja: &str) -> bool {
    let (hangul, hanja): (Vec<char>, Vec<char>) = (hangul.chars().collect(), hanja.chars().collect());
    !hangul.is_empty() && hangul.len() == hanja.len() && hangul.iter().all(|ch| crate::hanja::is_syllable(*ch))
        && hangul.iter().zip(&hanja).all(|(syllable, written)| syllable == written || crate::hanja::reading(*written).is_some())
        && hangul.iter().zip(&hanja).any(|(syllable, written)| syllable != written)
}

impl HanjaWords {
    /// Registers a word; false when it was already there.
    pub(crate) fn add(&mut self, hangul: &str, hanja: &str) -> bool {
        if self.words.iter().any(|(saved, written)| saved == hangul && written == hanja) {
            return false;
        }
        self.words.push((hangul.to_owned(), hanja.to_owned()));
        true
    }

    /// 한자 단어 지우기: forgets one registered word; false when it was not registered.
    pub(crate) fn remove(&mut self, hangul: &str, hanja: &str) -> bool {
        let before = self.words.len();
        self.words.retain(|(saved, written)| !(saved == hangul && written == hanja));
        self.words.len() != before
    }

    /// The longest registered word that ends `before` (the text before the caret), with every
    /// Hanja it was registered as: (its length in bytes, the Hangul word, the Hanja words).
    pub(crate) fn word_ending(&self, before: &str) -> Option<(usize, String, Vec<String>)> {
        let hangul = self.words.iter().map(|(word, _)| word.as_str())
            .filter(|word| before.ends_with(word))
            .max_by_key(|word| word.len())?;
        let written = self.words.iter().filter(|(word, _)| word == hangul).map(|(_, hanja)| hanja.clone()).collect();
        Some((hangul.len(), hangul.to_owned(), written))
    }
}

/// The 입력 형식 for a whole word: 漢字, 漢字(한글) or 한글(漢字).
pub(crate) fn formatted_word(hanja: &str, hangul: &str, form: usize) -> String {
    match form {
        1 => format!("{hanja}({hangul})"),
        2 => format!("{hangul}({hanja})"),
        _ => hanja.to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use super::{HanjaWords, MODE_SYLLABLES, MODE_WORD_ONCE, formatted_word, parse, render, valid_pair};

    #[test]
    fn words_round_trip_and_match_the_longest_ending() {
        assert!(valid_pair("한국", "韓國"));
        assert!(valid_pair("한국어", "韓國어"));
        assert!(!valid_pair("한국", "한국"), "nothing to convert");
        assert!(!valid_pair("한국", "韓"), "lengths differ");
        assert!(!valid_pair("abc", "韓國a"));
        let mut words = HanjaWords::default();
        assert_eq!(words.mode, MODE_SYLLABLES);
        assert!(words.add("국", "國"));
        assert!(words.add("한국", "韓國"));
        assert!(words.add("한국", "漢國"));
        assert!(!words.add("한국", "韓國"));
        assert!(words.add("국가", "國家"));
        assert!(words.remove("국가", "國家"));
        assert!(!words.remove("국가", "國家"), "already gone");
        words.mode = MODE_WORD_ONCE;
        let read = parse(&render(&words));
        assert_eq!(read, words);
        assert_eq!(read.word_ending("우리 한국"), Some(("한국".len(), "한국".to_owned(), vec!["韓國".to_owned(), "漢國".to_owned()])));
        assert_eq!(read.word_ending("민국").map(|(_, word, _)| word), Some("국".to_owned()));
        assert_eq!(read.word_ending("한글"), None);
        // Broken lines are skipped.
        assert_eq!(parse("mode\t9\n가\tx\n").words, Vec::new());
        assert_eq!(formatted_word("韓國", "한국", 1), "韓國(한국)");
        assert_eq!(formatted_word("韓國", "한국", 2), "한국(韓國)");
    }
}
