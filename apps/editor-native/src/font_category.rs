//! 탭별 목록's 제목, 본문 and 꾸미기 tabs. Hangul fills them from its own font catalogue; Jueony
//! sorts each installed family by its own rules instead: the family's name, and the OS/2 table of
//! its regular face (the IBM family class, the PANOSE numbers and the weight class).

/// The kind of font a 탭별 목록 tab gathers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum FontCategory {
    /// 제목: heavy or display faces made for headings.
    Title,
    /// 본문: text faces for running text.
    Body,
    /// 꾸미기: script, hand-written, decorative and symbol faces.
    Decorative,
}

/// The tabs in the order 탭별 목록 shows them, with their labels.
pub(crate) const TABS: [(FontCategory, &str); 3] = [(FontCategory::Title, "제목"), (FontCategory::Body, "본문"), (FontCategory::Decorative, "꾸미기")];

/// What the OS/2 table says about a face.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct FontTraits {
    /// usWeightClass: 400 regular, 700 bold, 900 black.
    pub(crate) weight: u16,
    /// The class (high byte) of sFamilyClass: 1–7 serifs, 8 sans serif, 9 ornamental, 10 scripts, 12 symbolic.
    pub(crate) family_class: u8,
    /// PANOSE: family kind, serif style, weight, proportion, and six more.
    pub(crate) panose: [u8; 10],
}

/// Reads the traits from an OS/2 table's bytes (big-endian); None when it is too short.
pub(crate) fn parse_os2(table: &[u8]) -> Option<FontTraits> {
    let panose: [u8; 10] = table.get(32..42)?.try_into().ok()?;
    Some(FontTraits { weight: u16::from_be_bytes([table[4], table[5]]), family_class: table[30], panose })
}

// PANOSE family kinds (byte 0) and the values the rules look at.
const PANOSE_HANDWRITTEN: u8 = 3;
const PANOSE_DECORATIVE: u8 = 4;
const PANOSE_SYMBOL: u8 = 5;
const PANOSE_TEXT: u8 = 2;
/// Text-face weight (byte 2) from which a face counts as heavy: 9 heavy, 10 black, 11 extra black.
const PANOSE_HEAVY: u8 = 9;
const PANOSE_BOLD: u8 = 8;
/// Text-face proportion (byte 3): 6 condensed, 8 very condensed.
const PANOSE_CONDENSED: [u8; 2] = [6, 8];
const CLASS_ORNAMENTAL: u8 = 9;
const CLASS_SCRIPT: u8 = 10;
const CLASS_SYMBOLIC: u8 = 12;
/// usWeightClass from which a regular face is a heading face: 800 extra bold.
const HEAVY_WEIGHT: u16 = 800;

/// Name parts that mark a hand-written, brush, decorative or symbol family.
const DECORATIVE_WORDS: [&str; 14] =
    ["script", "hand", "brush", "comic", "calligraph", "dings", "emoji", "ornament", "손글씨", "필기", "붓글씨", "캘리", "펜글씨", "장식"];
/// Name parts that mark a heading or display family.
const TITLE_WORDS: [&str; 13] =
    ["headline", "display", "title", "poster", "black", "heavy", "extrabold", "ultra", "견출", "견고딕", "견명조", "헤드라인", "제목"];

fn named(name: &str, words: &[&str]) -> bool {
    let lower = name.to_lowercase();
    words.iter().any(|word| lower.contains(word))
}

fn decorative(traits: &FontTraits) -> bool {
    matches!(traits.panose[0], PANOSE_HANDWRITTEN | PANOSE_DECORATIVE | PANOSE_SYMBOL)
        || matches!(traits.family_class, CLASS_ORNAMENTAL | CLASS_SCRIPT | CLASS_SYMBOLIC)
}

fn heavy(traits: &FontTraits) -> bool {
    let text = traits.panose[0] == PANOSE_TEXT;
    traits.weight >= HEAVY_WEIGHT
        || (text && traits.panose[2] >= PANOSE_HEAVY && traits.panose[2] <= 11)
        // A bold, condensed text face (as poster faces are) reads as a heading face.
        || (text && traits.panose[2] == PANOSE_BOLD && PANOSE_CONDENSED.contains(&traits.panose[3]))
}

/// The tab a family goes in: 꾸미기 first, then 제목, and 본문 for every other face. `traits`
/// are those of the family's regular face, or None when it has no OS/2 table.
pub(crate) fn category(name: &str, traits: Option<&FontTraits>) -> FontCategory {
    if named(name, &DECORATIVE_WORDS) || traits.is_some_and(decorative) {
        FontCategory::Decorative
    } else if named(name, &TITLE_WORDS) || traits.is_some_and(heavy) {
        FontCategory::Title
    } else {
        FontCategory::Body
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn traits(weight: u16, family_class: u8, panose: [u8; 4]) -> FontTraits {
        let mut all = [0; 10];
        all[..4].copy_from_slice(&panose);
        FontTraits { weight, family_class, panose: all }
    }

    #[test]
    fn script_ornamental_and_symbol_faces_are_decorative() {
        assert_eq!(category("Any", Some(&traits(400, 0, [3, 2, 5, 2]))), FontCategory::Decorative);
        assert_eq!(category("Any", Some(&traits(400, 0, [4, 2, 5, 2]))), FontCategory::Decorative);
        assert_eq!(category("Any", Some(&traits(400, 0, [5, 0, 0, 0]))), FontCategory::Decorative);
        assert_eq!(category("Any", Some(&traits(400, CLASS_SCRIPT, [0; 4]))), FontCategory::Decorative);
        assert_eq!(category("Any", Some(&traits(400, CLASS_ORNAMENTAL, [0; 4]))), FontCategory::Decorative);
        assert_eq!(category("Any", Some(&traits(400, CLASS_SYMBOLIC, [0; 4]))), FontCategory::Decorative);
        // A decorative face stays decorative however heavy it is.
        assert_eq!(category("Any Black", Some(&traits(900, CLASS_SCRIPT, [0; 4]))), FontCategory::Decorative);
    }

    #[test]
    fn heavy_and_condensed_bold_faces_are_for_titles() {
        assert_eq!(category("Any", Some(&traits(900, 8, [2, 11, 10, 3]))), FontCategory::Title);
        assert_eq!(category("Any", Some(&traits(800, 1, [0; 4]))), FontCategory::Title);
        assert_eq!(category("Any", Some(&traits(400, 8, [2, 11, 9, 3]))), FontCategory::Title);
        assert_eq!(category("Any", Some(&traits(400, 8, [2, 11, 8, 6]))), FontCategory::Title);
        // Bold alone is still a text face, and so is a non-text face whose byte 2 means something else.
        assert_eq!(category("Any", Some(&traits(700, 8, [2, 11, 8, 3]))), FontCategory::Body);
        assert_eq!(category("Any", Some(&traits(400, 0, [0, 0, 10, 0]))), FontCategory::Body);
    }

    #[test]
    fn regular_serif_and_sans_faces_are_for_body_text() {
        assert_eq!(category("Any", Some(&traits(400, 1, [2, 2, 6, 3]))), FontCategory::Body);
        assert_eq!(category("Any", Some(&traits(400, 8, [2, 11, 6, 4]))), FontCategory::Body);
        assert_eq!(category("Any", None), FontCategory::Body);
    }

    #[test]
    fn names_decide_where_the_table_says_nothing() {
        assert_eq!(category("Segoe Script", None), FontCategory::Decorative);
        assert_eq!(category("나눔손글씨 붓", None), FontCategory::Decorative);
        assert_eq!(category("Webdings", None), FontCategory::Decorative);
        assert_eq!(category("Arial Black", None), FontCategory::Title);
        assert_eq!(category("HY견고딕", None), FontCategory::Title);
        assert_eq!(category("HY헤드라인M", None), FontCategory::Title);
        assert_eq!(category("맑은 고딕", None), FontCategory::Body);
        // A name word wins over a plain table.
        assert_eq!(category("Some Display", Some(&traits(400, 8, [2, 11, 6, 4]))), FontCategory::Title);
    }

    #[test]
    fn the_os2_table_gives_weight_class_and_panose() {
        let mut table = vec![0_u8; 96];
        table[4..6].copy_from_slice(&900_u16.to_be_bytes());
        table[30] = CLASS_SCRIPT;
        table[31] = 1;
        table[32..42].copy_from_slice(&[3, 2, 6, 3, 0, 0, 0, 0, 0, 0]);
        let parsed = parse_os2(&table).unwrap();
        assert_eq!(parsed.weight, 900);
        assert_eq!(parsed.family_class, CLASS_SCRIPT);
        assert_eq!(parsed.panose[..4], [3, 2, 6, 3]);
        assert_eq!(parse_os2(&table[..41]), None);
    }

    #[test]
    fn the_tabs_come_in_hanguls_order() {
        assert_eq!(TABS.map(|(_, label)| label), ["제목", "본문", "꾸미기"]);
    }
}
