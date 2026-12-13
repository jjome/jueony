//! Korean readings of Han characters from the Unicode Unihan database (`kHangul`), for 한자 입력
//! (Hangul to Hanja candidates) and 한자 발음 표시 (the reading shown beside a Hanja).
//!
//! Each table line is `character<TAB>reading:sources …`. The sources mark the sets a reading
//! comes from: `0` KS X 1001, `1` KS X 1002, `E` the basic education characters and `N` the
//! characters allowed in names.

use std::collections::HashMap;
use std::sync::OnceLock;

const TABLE: &str = include_str!("../resources/hanja/hanja_readings.tsv");

/// One Hanja for a reading, with the sets that list it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Candidate {
    pub(crate) hanja: char,
    pub(crate) ks: bool,
    pub(crate) education: bool,
    pub(crate) name: bool,
}

/// The 한자 분류 목록 filters, in Hangul's order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Category {
    All,
    Ks,
    Name,
    Education,
}

impl Candidate {
    pub(crate) fn in_category(self, category: Category) -> bool {
        match category {
            Category::All => true,
            Category::Ks => self.ks,
            Category::Name => self.name,
            Category::Education => self.education,
        }
    }
}

struct Tables {
    by_reading: HashMap<char, Vec<Candidate>>,
    by_hanja: HashMap<char, Vec<char>>,
}

fn tables() -> &'static Tables {
    static TABLES: OnceLock<Tables> = OnceLock::new();
    TABLES.get_or_init(|| {
        let mut by_reading: HashMap<char, Vec<Candidate>> = HashMap::new();
        let mut by_hanja: HashMap<char, Vec<char>> = HashMap::new();
        for line in TABLE.lines() {
            let Some((hanja, readings)) = line.split_once('\t') else { continue };
            let Some(hanja) = hanja.chars().next() else { continue };
            for entry in readings.split(' ') {
                let (reading, sources) = entry.split_once(':').unwrap_or((entry, ""));
                let Some(reading) = reading.chars().next() else { continue };
                by_hanja.entry(hanja).or_default().push(reading);
                by_reading.entry(reading).or_default().push(Candidate {
                    hanja,
                    ks: sources.contains('0') || sources.contains('1'),
                    education: sources.contains('E'),
                    name: sources.contains('N'),
                });
            }
        }
        // Common characters first: the education set, then KS X 1001, then the rest.
        for list in by_reading.values_mut() {
            list.sort_by_key(|candidate| (!candidate.education, !candidate.ks, candidate.hanja));
        }
        Tables { by_reading, by_hanja }
    })
}

/// Hanja read as `syllable`, most common first.
pub(crate) fn candidates(syllable: char) -> &'static [Candidate] {
    tables().by_reading.get(&syllable).map_or(&[], Vec::as_slice)
}

/// The usual Korean reading of a Hanja.
pub(crate) fn reading(hanja: char) -> Option<char> {
    tables().by_hanja.get(&hanja).and_then(|list| list.first()).copied()
}

/// Every Korean reading Unihan gives a Hanja, in the table's order.
pub(crate) fn readings(hanja: char) -> Vec<char> {
    tables().by_hanja.get(&hanja).cloned().unwrap_or_default()
}

/// Whether `ch` is a precomposed Hangul syllable.
pub(crate) fn is_syllable(ch: char) -> bool {
    ('가'..='힣').contains(&ch)
}

/// The 입력 형식 choices: 漢字, 漢字(한글), 한글(漢字).
pub(crate) fn formatted(hanja: char, reading: char, form: usize) -> String {
    match form {
        1 => format!("{hanja}({reading})"),
        2 => format!("{reading}({hanja})"),
        _ => hanja.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::{Category, candidates, formatted, reading};

    #[test]
    fn readings_and_candidates_come_from_unihan() {
        assert_eq!(reading('韓'), Some('한'));
        assert_eq!(reading('國'), Some('국'));
        let han = candidates('한');
        assert!(han.iter().any(|candidate| candidate.hanja == '韓'));
        assert!(han.iter().any(|candidate| candidate.hanja == '漢'));
        // Education characters lead the list.
        assert!(han[0].education);
        assert!(han.iter().filter(|candidate| candidate.in_category(Category::Education)).count() < han.len());
        assert!(candidates('a').is_empty());
        assert_eq!(formatted('韓', '한', 0), "韓");
        assert_eq!(formatted('韓', '한', 1), "韓(한)");
        assert_eq!(formatted('韓', '한', 2), "한(韓)");
    }
}
