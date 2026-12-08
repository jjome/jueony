//! 상용구: short forms (준말) that expand to saved text (본말), kept per user in
//! `%LOCALAPPDATA%\Jueony\Phrases\phrases.tsv`.

use crate::profile_directory::{ProfileArea, ProfileDirectory};

/// One saved phrase.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Phrase {
    pub(crate) short: String,
    pub(crate) text: String,
}

fn file() -> Option<std::path::PathBuf> {
    named_file("phrases.tsv")
}

fn named_file(name: &str) -> Option<std::path::PathBuf> {
    let directory = ProfileDirectory::for_current_user(ProfileArea::Phrases).ok()?.ensure().ok()?;
    Some(directory.join(name))
}

/// 빠른 교정: Jueony's own starting list of 틀린 말 → 맞는 말, used until the user saves one.
const DEFAULT_CORRECTIONS: [(&str, &str); 11] = [
    ("(c)", "©"), ("(r)", "®"), ("(tm)", "™"), ("->", "→"), ("<-", "←"), ("=>", "⇒"), ("...", "…"),
    ("1/2", "½"), ("teh", "the"), ("adn", "and"), ("taht", "that"),
];

thread_local! {
    /// 빠른 교정 동작: on by default, as in Hangul.
    static QUICK_CORRECT: std::cell::Cell<bool> = const { std::cell::Cell::new(true) };
}

pub(crate) fn quick_correct_enabled() -> bool {
    QUICK_CORRECT.get()
}

pub(crate) fn toggle_quick_correct() {
    QUICK_CORRECT.set(!QUICK_CORRECT.get());
}

thread_local! {
    /// 빠른 교정 효과음: a short sound when a word is corrected, on by default as in Hangul.
    static QUICK_CORRECT_SOUND: std::cell::Cell<bool> = const { std::cell::Cell::new(true) };
}

pub(crate) fn quick_correct_sound() -> bool {
    QUICK_CORRECT_SOUND.get()
}

pub(crate) fn toggle_quick_correct_sound() {
    QUICK_CORRECT_SOUND.set(!QUICK_CORRECT_SOUND.get());
}

/// 문자표's registered characters, shown as 사용자 문자표's 사용자 등록 문자.
pub(crate) fn load_symbols() -> Vec<char> {
    named_file("symbols.txt").and_then(|path| std::fs::read_to_string(path).ok()).unwrap_or_default()
        .chars().filter(|ch| !ch.is_control() && !ch.is_whitespace()).collect()
}

pub(crate) fn save_symbols(symbols: &[char]) -> bool {
    named_file("symbols.txt").is_some_and(|path| std::fs::write(path, symbols.iter().collect::<String>()).is_ok())
}

/// 편집 용지's registered paper kinds: name, short edge and long edge in millimetres.
pub(crate) fn load_papers() -> Vec<(String, f64, f64)> {
    let source = named_file("papers.tsv").and_then(|path| std::fs::read_to_string(path).ok()).unwrap_or_default();
    source.lines().filter_map(|line| {
        let mut parts = line.split('\t');
        let (name, short, long) = (parts.next()?, parts.next()?.parse::<f64>().ok()?, parts.next()?.parse::<f64>().ok()?);
        (!name.is_empty() && short > 0.0 && long > 0.0).then(|| (name.to_owned(), short, long))
    }).collect()
}

pub(crate) fn save_papers(papers: &[(String, f64, f64)]) -> bool {
    let text: String = papers.iter().map(|(name, short, long)| format!("{name}\t{short}\t{long}\n")).collect();
    named_file("papers.tsv").is_some_and(|path| std::fs::write(path, text).is_ok())
}

/// The 빠른 교정 list: the user's saved one, or Jueony's starting list.
pub(crate) fn load_corrections() -> Vec<Phrase> {
    match named_file("quick_correct.tsv").and_then(|path| std::fs::read_to_string(path).ok()) {
        Some(source) => parse(&source),
        None => DEFAULT_CORRECTIONS.iter().map(|(short, text)| Phrase { short: (*short).to_owned(), text: (*text).to_owned() }).collect(),
    }
}

pub(crate) fn save_corrections(corrections: &[Phrase]) -> bool {
    named_file("quick_correct.tsv").is_some_and(|path| std::fs::write(path, format(corrections)).is_ok())
}

/// 변경 내용 표시 설정 as the user last set it.
pub(crate) fn load_track_display() -> crate::track_display_dialog::Display {
    named_file("track_display.txt").and_then(|path| std::fs::read_to_string(path).ok())
        .and_then(|line| crate::track_display_dialog::Display::from_line(&line)).unwrap_or_default()
}

pub(crate) fn save_track_display(display: crate::track_display_dialog::Display) -> bool {
    named_file("track_display.txt").is_some_and(|path| std::fs::write(path, display.to_line()).is_ok())
}

/// 환경 설정 choices Jueony acts on: 파일 메뉴에 최근 문서 보이기, 확인하고 끝내기, 제목 표시줄에 파일 경로 표시.
pub(crate) const SHOW_RECENT: u16 = 3003;
pub(crate) const CONFIRM_QUIT: u16 = 3017;
pub(crate) const TITLE_PATH: u16 = 3711;
/// Each kept choice with its state before the user saves one, as Hangul starts.
pub(crate) const PREFERENCES: [(u16, bool); 3] = [(SHOW_RECENT, true), (CONFIRM_QUIT, false), (TITLE_PATH, false)];

thread_local! {
    static PREFERENCE_CACHE: std::cell::RefCell<Option<Vec<(u16, bool)>>> = const { std::cell::RefCell::new(None) };
}

/// Reads `id=0|1` lines; a choice that is missing or damaged keeps its starting state.
pub(crate) fn parse_preferences(source: &str) -> Vec<(u16, bool)> {
    PREFERENCES.iter().map(|&(id, start)| {
        let saved = source.lines().find_map(|line| {
            let (key, value) = line.split_once('=')?;
            if key.trim().parse::<u16>().ok()? != id {
                return None;
            }
            match value.trim() { "1" => Some(true), "0" => Some(false), _ => None }
        });
        (id, saved.unwrap_or(start))
    }).collect()
}

pub(crate) fn format_preferences(values: &[(u16, bool)]) -> String {
    values.iter().map(|&(id, on)| format!("{id}={}\n", u8::from(on))).collect()
}

/// Whether a kept 환경 설정 choice is on. Tests never read the user's file.
pub(crate) fn preference(id: u16) -> bool {
    PREFERENCE_CACHE.with_borrow_mut(|cache| {
        let values = cache.get_or_insert_with(|| {
            let source = if cfg!(test) { None } else { named_file("preferences.txt").and_then(|path| std::fs::read_to_string(path).ok()) };
            parse_preferences(&source.unwrap_or_default())
        });
        values.iter().any(|&(kept, on)| kept == id && on)
    })
}

pub(crate) fn save_preferences(values: &[(u16, bool)]) -> bool {
    PREFERENCE_CACHE.set(Some(values.to_vec()));
    named_file("preferences.txt").is_some_and(|path| std::fs::write(path, format_preferences(values)).is_ok())
}

/// 로마자 등록: Hangul words with the spelling the user saved for them.
pub(crate) fn load_romans() -> Vec<Phrase> {
    named_file("romans.tsv").and_then(|path| std::fs::read_to_string(path).ok()).map(|source| parse(&source)).unwrap_or_default()
}

pub(crate) fn save_romans(romans: &[Phrase]) -> bool {
    named_file("romans.tsv").is_some_and(|path| std::fs::write(path, format(romans)).is_ok())
}

/// 외래어 표기: foreign words (lower case) with the Hangul spelling the user gave them.
pub(crate) fn load_loanwords() -> Vec<Phrase> {
    named_file("loanwords.tsv").and_then(|path| std::fs::read_to_string(path).ok()).map(|source| parse(&source)).unwrap_or_default()
}

pub(crate) fn save_loanwords(loanwords: &[Phrase]) -> bool {
    named_file("loanwords.tsv").is_some_and(|path| std::fs::write(path, format(loanwords)).is_ok())
}

/// The correction for the word just typed before a space: (replacement, word length in bytes).
pub(crate) fn correction<'a>(corrections: &'a [Phrase], before_space: &str) -> Option<(&'a str, usize)> {
    let word_start = before_space.char_indices().rev().find(|(_, ch)| ch.is_whitespace()).map_or(0, |(at, ch)| at + ch.len_utf8());
    let word = &before_space[word_start..];
    corrections.iter().find(|entry| entry.short == word).map(|entry| (entry.text.as_str(), word.len()))
}

/// Reads the list from its text form: one `short<TAB>text` per line, tabs and line breaks in
/// the text escaped as `\t` and `\n`.
pub(crate) fn parse(source: &str) -> Vec<Phrase> {
    source.lines().filter_map(|line| {
        let (short, text) = line.split_once('\t')?;
        let text = text.replace("\\n", "\n").replace("\\t", "\t").replace("\\\\", "\\");
        (!short.is_empty()).then(|| Phrase { short: short.to_owned(), text })
    }).collect()
}

pub(crate) fn format(phrases: &[Phrase]) -> String {
    phrases.iter().map(|phrase| {
        let text = phrase.text.replace('\\', "\\\\").replace('\t', "\\t").replace('\n', "\\n");
        format!("{}\t{}\n", phrase.short, text)
    }).collect()
}

pub(crate) fn load() -> Vec<Phrase> {
    file().and_then(|path| std::fs::read_to_string(path).ok()).map(|source| parse(&source)).unwrap_or_default()
}

pub(crate) fn save(phrases: &[Phrase]) -> bool {
    file().is_some_and(|path| std::fs::write(path, format(phrases)).is_ok())
}

/// Adds or replaces the phrase for `short`.
pub(crate) fn upsert(phrases: &mut Vec<Phrase>, short: &str, text: &str) {
    match phrases.iter_mut().find(|phrase| phrase.short == short) {
        Some(phrase) => phrase.text = text.to_owned(),
        None => phrases.push(Phrase { short: short.to_owned(), text: text.to_owned() }),
    }
}

/// The saved text for the word that ends at the caret, and that word's length in bytes.
pub(crate) fn expansion<'a>(phrases: &'a [Phrase], before_caret: &str) -> Option<(&'a str, usize)> {
    phrases.iter()
        .filter(|phrase| before_caret.ends_with(&phrase.short))
        .filter(|phrase| {
            // The short form must be a whole word, not the end of a longer one.
            before_caret[..before_caret.len() - phrase.short.len()].chars().last().is_none_or(char::is_whitespace)
        })
        .max_by_key(|phrase| phrase.short.len())
        .map(|phrase| (phrase.text.as_str(), phrase.short.len()))
}

#[cfg(test)]
mod tests {
    use super::{
        CONFIRM_QUIT, PREFERENCES, Phrase, SHOW_RECENT, TITLE_PATH, correction, expansion, format, format_preferences, parse,
        parse_preferences, preference, upsert,
    };

    #[test]
    fn quick_correct_replaces_a_whole_typed_word() {
        let list = vec![Phrase { short: "(c)".into(), text: "©".into() }, Phrase { short: "teh".into(), text: "the".into() }];
        assert_eq!(correction(&list, "see teh"), Some(("the", 3)));
        assert_eq!(correction(&list, "(c)"), Some(("©", 3)));
        assert_eq!(correction(&list, "seteh"), None);
        assert_eq!(correction(&list, "tea"), None);
    }

    #[test]
    fn phrases_round_trip_and_expand_whole_words() {
        let mut phrases = Vec::new();
        upsert(&mut phrases, "ㄱㅅ", "감사합니다.");
        upsert(&mut phrases, "주소", "서울특별시\t중구\n세종대로");
        upsert(&mut phrases, "ㄱㅅ", "고맙습니다.");
        assert_eq!(phrases.len(), 2);
        assert_eq!(parse(&format(&phrases)), phrases);
        assert_eq!(expansion(&phrases, "인사 ㄱㅅ"), Some(("고맙습니다.", "ㄱㅅ".len())));
        assert_eq!(expansion(&phrases, "ㄱㅅ"), Some(("고맙습니다.", "ㄱㅅ".len())));
        assert_eq!(expansion(&phrases, "새주소"), None);
        assert_eq!(expansion(&[Phrase { short: "a".into(), text: "b".into() }], "x"), None);
    }

    #[test]
    fn preferences_keep_their_start_until_a_valid_line_changes_them() {
        assert_eq!(parse_preferences(""), PREFERENCES.to_vec());
        assert_eq!(parse_preferences("3003=0\n3711=1\n3017=yes\n9=1\n"), vec![(3003, false), (3017, false), (3711, true)]);
        let saved = [(3003, false), (3017, true), (3711, true)];
        assert_eq!(parse_preferences(&format_preferences(&saved)), saved.to_vec());
        assert!(preference(SHOW_RECENT) && !preference(CONFIRM_QUIT) && !preference(TITLE_PATH));
    }
}
