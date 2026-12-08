//! 개인 정보 바꾸기: finds personal details in text (phone numbers, card numbers, e-mail and IP
//! addresses, account numbers, birth dates, resident and foreigner registration numbers, and
//! any other text the user names) and masks them.

use std::cell::{Cell, RefCell};
use std::ops::Range;

thread_local! {
    /// 사용자 정의: the words the user listed, kept for the session, and whether they are searched.
    static CUSTOM_WORDS: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
    static CUSTOM_ON: Cell<bool> = const { Cell::new(false) };
}

/// The 사용자 정의 words.
pub(crate) fn custom_words() -> Vec<String> {
    CUSTOM_WORDS.with(|words| words.borrow().clone())
}

/// Stores the 사용자 정의 words from a comma-separated list; blanks and repeats are dropped.
pub(crate) fn set_custom_words(list: &str) {
    let mut words: Vec<String> = Vec::new();
    for word in list.split(',').map(str::trim).filter(|word| !word.is_empty()) {
        if !words.iter().any(|kept| kept == word) {
            words.push(word.to_owned());
        }
    }
    CUSTOM_WORDS.with(|kept| *kept.borrow_mut() = words);
}

/// Whether `find` also looks for the 사용자 정의 words.
pub(crate) fn use_custom_words(on: bool) {
    CUSTOM_ON.with(|cell| cell.set(on));
}

/// The kinds in Hangul's dialog order (left column, then right).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Kind {
    Phone,
    Email,
    Ip,
    Birth,
    Resident,
    Foreigner,
    Card,
    Account,
    /// A Korean postal address: a region name through a road or district name and its number.
    Address,
}

pub(crate) const KINDS: [Kind; 8] =
    [Kind::Phone, Kind::Email, Kind::Ip, Kind::Birth, Kind::Resident, Kind::Foreigner, Kind::Card, Kind::Account];

/// The names an address starts with: the metropolitan cities and provinces, long or short.
const REGIONS: [&str; 17] = ["서울", "부산", "대구", "인천", "광주", "대전", "울산", "세종", "경기", "강원", "충북", "충남", "전북", "전남", "경북", "경남", "제주"];
const LONG_REGIONS: [&str; 6] = ["충청북도", "충청남도", "전라북도", "전라남도", "경상북도", "경상남도"];

/// Addresses in `text`: a word starting with a region name, then within six words a road or
/// district name (…로, …길, …동, …리, …가) directly followed by its number.
fn addresses(text: &str) -> Vec<Range<usize>> {
    let words: Vec<(usize, &str)> = text.split_whitespace()
        .map(|word| (word.as_ptr() as usize - text.as_ptr() as usize, word)).collect();
    let mut found = Vec::new();
    let mut index = 0;
    while index < words.len() {
        let (start, word) = words[index];
        let region = REGIONS.iter().chain(&LONG_REGIONS).any(|region| word.starts_with(region));
        let end = region.then(|| (index + 1..words.len().min(index + 7)).find(|&next| {
            let number = words[next].1;
            let name = words[next - 1].1;
            next > index + 1 && number.starts_with(|ch: char| ch.is_ascii_digit())
                && ["로", "길", "동", "리", "가"].iter().any(|suffix| name.ends_with(suffix))
        })).flatten();
        match end {
            Some(last) => {
                let (at, number) = words[last];
                let number = number.trim_end_matches(|ch: char| !ch.is_alphanumeric());
                found.push(start..at + number.len());
                index = last + 1;
            }
            None => index += 1,
        }
    }
    found
}

/// Characters that make up one candidate token.
fn token_char(ch: char) -> bool {
    ch.is_ascii_alphanumeric() || matches!(ch, '-' | '.' | '@' | '_' | '+')
}

fn digit_groups(token: &str, separator: char) -> Option<Vec<&str>> {
    let groups: Vec<&str> = token.split(separator).collect();
    groups.iter().all(|group| !group.is_empty() && group.bytes().all(|byte| byte.is_ascii_digit())).then_some(groups)
}

fn lengths(groups: &[&str]) -> Vec<usize> {
    groups.iter().map(|group| group.len()).collect()
}

fn is_phone(token: &str) -> bool {
    if let Some(groups) = digit_groups(token, '-') {
        if groups.len() == 3 && groups[0].starts_with('0') {
            let l = lengths(&groups);
            return (2..=3).contains(&l[0]) && (3..=4).contains(&l[1]) && l[2] == 4;
        }
        if groups.len() == 1 {
            // A mobile number written without dashes: 01012345678.
            return token.starts_with("01") && (10..=11).contains(&token.len());
        }
    }
    false
}

fn is_email(token: &str) -> bool {
    let Some((user, domain)) = token.split_once('@') else { return false };
    !user.is_empty() && !domain.contains('@') && domain.split('.').count() >= 2 && domain.split('.').all(|part| !part.is_empty())
}

fn is_ip(token: &str) -> bool {
    digit_groups(token, '.').is_some_and(|groups| {
        groups.len() == 4 && groups.iter().all(|group| group.len() <= 3 && group.parse::<u16>().is_ok_and(|value| value <= 255))
    })
}

fn is_birth(token: &str) -> bool {
    ['-', '.', '/'].iter().any(|&separator| {
        digit_groups(token, separator).is_some_and(|groups| {
            groups.len() == 3 && groups[0].len() == 4
                && groups[0].parse::<u16>().is_ok_and(|year| (1900..=2099).contains(&year))
                && groups[1].len() <= 2 && groups[1].parse::<u8>().is_ok_and(|month| (1..=12).contains(&month))
                && groups[2].len() <= 2 && groups[2].parse::<u8>().is_ok_and(|day| (1..=31).contains(&day))
        })
    })
}

/// 주민등록번호 (back half starting 1–4) or 외국인등록번호 (5–8): six digits, a dash, seven.
fn registration(token: &str) -> Option<bool> {
    let groups = digit_groups(token, '-')?;
    (lengths(&groups) == [6, 7]).then(|| matches!(groups[1].as_bytes()[0], b'5'..=b'8'))
}

fn is_card(token: &str) -> bool {
    digit_groups(token, '-').is_some_and(|groups| lengths(&groups) == [4, 4, 4, 4])
        || (token.len() == 16 && token.bytes().all(|byte| byte.is_ascii_digit()))
}

fn is_account(token: &str) -> bool {
    digit_groups(token, '-').is_some_and(|groups| {
        let digits: usize = groups.iter().map(|group| group.len()).sum();
        groups.len() >= 3 && (10..=16).contains(&digits)
    })
}

fn matches(kind: Kind, token: &str) -> bool {
    match kind {
        Kind::Phone => is_phone(token),
        Kind::Email => is_email(token),
        Kind::Ip => is_ip(token),
        Kind::Birth => is_birth(token),
        Kind::Resident => registration(token) == Some(false),
        Kind::Foreigner => registration(token) == Some(true),
        Kind::Card => is_card(token),
        Kind::Account => is_account(token),
        // Addresses span several words; `addresses` finds them.
        Kind::Address => false,
    }
}

/// Byte ranges of the chosen kinds in `text`, and of each occurrence of `other` when given, in
/// order and without overlaps.
pub(crate) fn find(text: &str, kinds: &[Kind], other: Option<&str>) -> Vec<Range<usize>> {
    let mut found = Vec::new();
    let mut start = None;
    for (at, ch) in text.char_indices().chain(std::iter::once((text.len(), ' '))) {
        match (token_char(ch), start) {
            (true, None) => start = Some(at),
            (false, Some(from)) => {
                // A sentence's closing full stop is not part of the token.
                let token = text[from..at].trim_end_matches('.');
                // More specific kinds first, so a resident number is not taken for an account.
                let order = [Kind::Resident, Kind::Foreigner, Kind::Card, Kind::Phone, Kind::Email, Kind::Ip, Kind::Birth, Kind::Account];
                if order.iter().filter(|kind| kinds.contains(kind)).any(|kind| matches(*kind, token)) {
                    found.push(from..from + token.len());
                }
                start = None;
            }
            _ => {}
        }
    }
    if kinds.contains(&Kind::Address) {
        found.extend(addresses(text));
    }
    if let Some(other) = other.filter(|other| !other.is_empty()) {
        found.extend(text.match_indices(other).map(|(at, _)| at..at + other.len()));
    }
    if CUSTOM_ON.with(Cell::get) {
        for word in custom_words() {
            found.extend(text.match_indices(word.as_str()).map(|(at, _)| at..at + word.len()));
        }
    }
    // Longer finds win where two start together.
    found.sort_by_key(|range| (range.start, std::cmp::Reverse(range.end)));
    let mut kept: Vec<Range<usize>> = Vec::new();
    for range in found {
        if kept.last().is_none_or(|last| range.start >= last.end) {
            kept.push(range);
        }
    }
    kept
}

/// `found` with its letters and digits replaced by `mask`; separators stay, as Hangul shows.
pub(crate) fn masked(found: &str, mask: char) -> String {
    found.chars().map(|ch| if ch.is_alphanumeric() { mask } else { ch }).collect()
}

/// 개인 정보 찾아서 보호: the password and the details hidden behind each mask text, kept for this
/// session so 보호 해제 can put them back.
#[derive(Default)]
pub(crate) struct Protection {
    pub(crate) password: Option<String>,
    /// Each mask text with the originals it hides, in document order.
    records: Vec<(String, Vec<String>)>,
}

impl Protection {
    /// Records that `original`, now shown as `masked`, is the `index`-th occurrence of that mask.
    pub(crate) fn add(&mut self, masked: &str, index: usize, original: String) {
        match self.records.iter_mut().find(|(text, _)| text == masked) {
            Some((_, originals)) => originals.insert(index.min(originals.len()), original),
            None => self.records.push((masked.to_owned(), vec![original])),
        }
    }

    pub(crate) fn is_empty(&self) -> bool {
        self.records.is_empty()
    }

    /// Takes every record, leaving nothing protected.
    pub(crate) fn take(&mut self) -> Vec<(String, Vec<String>)> {
        std::mem::take(&mut self.records)
    }
}

thread_local! {
    static PROTECTION: std::cell::RefCell<Protection> = std::cell::RefCell::new(Protection::default());
}

pub(crate) fn protection<R>(change: impl FnOnce(&mut Protection) -> R) -> R {
    PROTECTION.with_borrow_mut(change)
}

/// Hangul asks for a protection password of at least five characters, typed twice alike.
pub(crate) fn password_problem(password: &str, confirmation: &str) -> Option<&'static str> {
    if password.chars().count() < 5 {
        Some("암호는 5자 이상 입력하세요.")
    } else if password != confirmation {
        Some("암호가 일치하지 않습니다.")
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::{KINDS, Kind, custom_words, find, masked, set_custom_words, use_custom_words};

    #[test]
    fn custom_words_are_found_only_while_switched_on() {
        set_custom_words("홍길동, 비밀 과제 ,홍길동,");
        assert_eq!(custom_words(), ["홍길동", "비밀 과제"]);
        let text = "담당 홍길동, 비밀 과제 참여";
        assert!(find(text, &[], None).is_empty());
        use_custom_words(true);
        let found: Vec<&str> = find(text, &[], None).into_iter().map(|range| &text[range]).collect();
        use_custom_words(false);
        set_custom_words("");
        assert_eq!(found, ["홍길동", "비밀 과제"]);
    }

    #[test]
    fn addresses_run_from_the_region_to_the_number() {
        let text = "주소는 서울특별시 종로구 세종대로 209, 그리고 경기도 성남시 분당구 정자동 178-1 입니다. 서울 날씨는 맑음 3 도.";
        let found: Vec<&str> = find(text, &[Kind::Address], None).into_iter().map(|range| &text[range]).collect();
        assert_eq!(found, ["서울특별시 종로구 세종대로 209", "경기도 성남시 분당구 정자동 178-1"]);
        assert!(find(text, &KINDS, None).is_empty());
    }

    #[test]
    fn each_kind_is_found_and_masked_without_touching_plain_numbers() {
        let text = "전화 010-1234-5678, 02-123-4567, 메일 a.b@example.co.kr, IP 192.168.0.1, 생일 1990-05-17. \
                    주민 900517-1234567 외국인 900517-5234567 카드 1234-5678-9012-3456 계좌 123-456789-01-234 수량 1234.";
        let all = find(text, &KINDS, None);
        let words: Vec<&str> = all.iter().map(|range| &text[range.clone()]).collect();
        assert_eq!(words, [
            "010-1234-5678", "02-123-4567", "a.b@example.co.kr", "192.168.0.1", "1990-05-17",
            "900517-1234567", "900517-5234567", "1234-5678-9012-3456", "123-456789-01-234",
        ]);
        let only_resident = find(text, &[Kind::Resident], None);
        assert_eq!(only_resident.iter().map(|range| &text[range.clone()]).collect::<Vec<_>>(), ["900517-1234567"]);
        let other = find("홍길동과 홍길동", &[], Some("홍길동"));
        assert_eq!(other.len(), 2);
        assert_eq!(masked("010-1234-5678", '*'), "***-****-****");
        assert_eq!(masked("a.b@x.kr", 'X'), "X.X@X.XX");
    }
}

#[cfg(test)]
mod protection_tests {
    use super::{Protection, password_problem};

    #[test]
    fn protected_details_keep_document_order_per_mask() {
        let mut protection = Protection::default();
        protection.add("***-****-****", 0, "010-2222-2222".to_owned());
        protection.add("***-****-****", 0, "010-1111-1111".to_owned());
        protection.add("*@*.**", 0, "a@b.kr".to_owned());
        assert!(!protection.is_empty());
        let records = protection.take();
        assert_eq!(records[0].1, ["010-1111-1111", "010-2222-2222"]);
        assert_eq!(records[1].1, ["a@b.kr"]);
        assert!(protection.is_empty());
        assert_eq!(password_problem("1234", "1234"), Some("암호는 5자 이상 입력하세요."));
        assert_eq!(password_problem("12345", "12346"), Some("암호가 일치하지 않습니다."));
        assert_eq!(password_problem("12345", "12345"), None);
    }
}
