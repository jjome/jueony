//! 표 자동 채우기 (A on a cell block): finds the rule of the first cells and goes on with it, from
//! the lists Jueony knows (요일, 십간, 십이지, 월, 가나다, ABC …), the user's own lists, numbers with
//! text around them and dates. Without a rule the texts repeat.

/// A list 자동 채우기 goes round in.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct FillList {
    pub(crate) title: String,
    pub(crate) items: Vec<String>,
}

const STEMS: &str = "갑을병정무기경신임계";
const BRANCHES: &str = "자축인묘진사오미신유술해";
const HANJA_STEMS: &str = "甲乙丙丁戊己庚辛壬癸";
const HANJA_BRANCHES: &str = "子丑寅卯辰巳午未申酉戌亥";
const DAYS: [&str; 7] = ["Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday", "Sunday"];
const MONTHS: [&str; 12] = [
    "January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December",
];

fn words(title: &str, items: &str) -> FillList {
    FillList { title: title.to_owned(), items: items.split(' ').map(str::to_owned).collect() }
}

fn letters(title: &str, items: &str) -> FillList {
    FillList { title: title.to_owned(), items: items.chars().map(String::from).collect() }
}

/// 육십갑자 from ten stems and twelve branches.
fn sixty(title: &str, stems: &str, branches: &str) -> FillList {
    let (stems, branches): (Vec<char>, Vec<char>) = (stems.chars().collect(), branches.chars().collect());
    FillList {
        title: title.to_owned(),
        items: (0..60).map(|index| [stems[index % stems.len()], branches[index % branches.len()]].iter().collect()).collect(),
    }
}

/// Jueony's own lists.
pub(crate) fn known_lists() -> Vec<FillList> {
    let mut lists = vec![
        letters("요일", "월화수목금토일"),
        words("요일", "월요일 화요일 수요일 목요일 금요일 토요일 일요일"),
        letters("요일 (한자)", "月火水木金土日"),
        words("월", "1월 2월 3월 4월 5월 6월 7월 8월 9월 10월 11월 12월"),
        words("월 (우리말)", "일월 이월 삼월 사월 오월 유월 칠월 팔월 구월 시월 십일월 십이월"),
        letters("십간", STEMS),
        letters("십간 (한자)", HANJA_STEMS),
        letters("십이지", BRANCHES),
        letters("십이지 (한자)", HANJA_BRANCHES),
        sixty("육십갑자", STEMS, BRANCHES),
        sixty("육십갑자 (한자)", HANJA_STEMS, HANJA_BRANCHES),
        letters("가나다", "가나다라마바사아자차카타파하"),
        letters("ㄱㄴㄷ", "ㄱㄴㄷㄹㅁㅂㅅㅇㅈㅊㅋㅌㅍㅎ"),
        words("자음 이름", "기역 니은 디귿 리을 미음 비읍 시옷 이응 지읒 치읓 키읔 티읕 피읖 히읗"),
        letters("ABC", "ABCDEFGHIJKLMNOPQRSTUVWXYZ"),
        letters("abc", "abcdefghijklmnopqrstuvwxyz"),
        words("차례", "첫째 둘째 셋째 넷째 다섯째 여섯째 일곱째 여덟째 아홉째 열째 열한째 열두째"),
        words("수", "하나 둘 셋 넷 다섯 여섯 일곱 여덟 아홉 열 열하나 열둘 열셋 열넷 열다섯 열여섯 열일곱 열여덟 열아홉 스물"),
        words("절기", "입춘 우수 경칩 춘분 청명 곡우 입하 소만 망종 하지 소서 대서 입추 처서 백로 추분 한로 상강 입동 소설 대설 동지 소한 대한"),
        words("사분기", "1/4분기 2/4분기 3/4분기 4/4분기"),
        words("영어 차례", "first second third fourth fifth sixth seventh eighth ninth tenth"),
        words("로마 숫자", "Ⅰ Ⅱ Ⅲ Ⅳ Ⅴ Ⅵ Ⅶ Ⅷ Ⅸ Ⅹ"),
        letters("동그라미 숫자", "①②③④⑤⑥⑦⑧⑨⑩⑪⑫⑬⑭⑮⑯⑰⑱⑲⑳"),
    ];
    for (title, names) in [("영어 요일", DAYS.as_slice()), ("영어 월", MONTHS.as_slice())] {
        // Whole and three-letter names, each as written, in capitals and in small letters.
        for short in [false, true] {
            let cut = |name: &&str| if short { name[..3].to_owned() } else { (*name).to_owned() };
            lists.push(FillList { title: title.to_owned(), items: names.iter().map(cut).collect() });
            lists.push(FillList { title: title.to_owned(), items: names.iter().map(|name| cut(name).to_uppercase()).collect() });
            lists.push(FillList { title: title.to_owned(), items: names.iter().map(|name| cut(name).to_lowercase()).collect() });
        }
    }
    lists
}

/// The user's lists, one to a line: the title, then the items, with tabs between.
fn parse(source: &str) -> Vec<FillList> {
    source.lines().filter_map(|line| {
        let mut parts = line.split('\t').map(str::to_owned);
        let title = parts.next()?;
        let items: Vec<String> = parts.filter(|item| !item.is_empty()).collect();
        (!items.is_empty()).then_some(FillList { title, items })
    }).collect()
}

fn format(lists: &[FillList]) -> String {
    let clean = |text: &str| text.replace(['\t', '\r', '\n'], " ");
    lists.iter().map(|list| {
        std::iter::once(clean(&list.title)).chain(list.items.iter().map(|item| clean(item))).collect::<Vec<_>>().join("\t") + "\n"
    }).collect()
}

const FILE: &str = "autofill.tsv";

pub(crate) fn load_lists() -> Vec<FillList> {
    crate::phrases::named_file(FILE).and_then(|path| std::fs::read_to_string(path).ok()).map(|source| parse(&source)).unwrap_or_default()
}

pub(crate) fn save_lists(lists: &[FillList]) -> bool {
    crate::phrases::named_file(FILE).is_some_and(|path| std::fs::write(path, format(lists)).is_ok())
}

/// Days from 1970-01-01, and back.
fn day_number(year: i64, month: i64, day: i64) -> i64 {
    let year = if month <= 2 { year - 1 } else { year };
    let era = year.div_euclid(400);
    let of_era = year - era * 400;
    let of_year = (153 * ((month + 9) % 12) + 2) / 5 + day - 1;
    era * 146_097 + of_era * 365 + of_era / 4 - of_era / 100 + of_year - 719_468
}

fn date_of(number: i64) -> (i64, i64, i64) {
    let number = number + 719_468;
    let era = number.div_euclid(146_097);
    let of_era = number - era * 146_097;
    let year = (of_era - of_era / 1460 + of_era / 36_524 - of_era / 146_096) / 365;
    let of_year = of_era - (365 * year + year / 4 - year / 100);
    let month = (5 * of_year + 2) / 153;
    let (day, month) = (of_year - (153 * month + 2) / 5 + 1, if month < 10 { month + 3 } else { month - 9 });
    (year + era * 400 + i64::from(month <= 2), month, day)
}

/// How a date is written: its separators and whether months and days have two digits.
#[derive(Clone, Debug, PartialEq, Eq)]
struct DateLook {
    parts: [String; 3],
    padded: bool,
}

fn read_date(text: &str) -> Option<(DateLook, (i64, i64, i64))> {
    let mut numbers = Vec::new();
    let mut parts = Vec::new();
    let mut rest = text;
    while let Some(start) = rest.find(|ch: char| ch.is_ascii_digit()) {
        let digits = rest[start..].find(|ch: char| !ch.is_ascii_digit()).map_or(rest.len(), |end| start + end);
        if start > 0 || !numbers.is_empty() {
            parts.push(rest[..start].to_owned());
        }
        numbers.push(&rest[start..digits]);
        rest = &rest[digits..];
    }
    parts.push(rest.to_owned());
    let ([year, month, day], Ok(parts)) = (numbers.as_slice(), <[String; 3]>::try_from(parts)) else { return None };
    let known = [["-", "-", ""], [".", ".", ""], [".", ".", "."], [". ", ". ", "."], ["/", "/", ""], ["년 ", "월 ", "일"], ["년", "월", "일"]];
    if year.len() != 4 || month.len() > 2 || day.len() > 2 || !known.iter().any(|look| parts.iter().map(String::as_str).eq(look.iter().copied())) {
        return None;
    }
    let date = (year.parse().ok()?, month.parse().ok()?, day.parse().ok()?);
    let padded = month.len() == 2 && day.len() == 2;
    (date_of(day_number(date.0, date.1, date.2)) == date).then_some((DateLook { parts, padded }, date))
}

/// The rule found in the first cells of a line.
enum Rule {
    List { items: Vec<String>, start: i64, step: i64 },
    /// Text with one number in it that goes up by `step`; `places` decimals, `width` digits at least.
    Number { before: String, after: String, start: i128, step: i128, places: usize, width: usize },
    /// Dates `days` apart, or `months` apart on the same day.
    Date { look: DateLook, start: (i64, i64, i64), days: i64, months: i64 },
    /// The texts in turn, each from the cell it was read in.
    Repeat(Vec<(usize, String)>),
}

/// The places of the numbers in `text`, a decimal part included.
fn numbers(text: &str) -> Vec<std::ops::Range<usize>> {
    let bytes = text.as_bytes();
    let mut found = Vec::new();
    let mut at = 0;
    while at < bytes.len() {
        if !bytes[at].is_ascii_digit() {
            at += 1;
            continue;
        }
        let start = at;
        while at < bytes.len() && bytes[at].is_ascii_digit() { at += 1; }
        if at + 1 < bytes.len() && bytes[at] == b'.' && bytes[at + 1].is_ascii_digit() {
            let mut end = at + 1;
            while end < bytes.len() && bytes[end].is_ascii_digit() { end += 1; }
            // 1.2.3 is no decimal number.
            if bytes.get(end) != Some(&b'.') && !found.last().is_some_and(|last: &std::ops::Range<usize>| last.end + 1 == start && bytes[last.end] == b'.') {
                at = end;
            }
        }
        // A sign belongs to a number that starts the text.
        let start = if start == 1 && bytes[0] == b'-' { 0 } else { start };
        found.push(start..at);
    }
    found
}

/// `text` as a whole number of its last decimal place, and how many places it has.
fn scaled(text: &str) -> Option<(i128, usize)> {
    let places = text.split_once('.').map_or(0, |(_, part)| part.len());
    if text.len() > 30 {
        return None;
    }
    Some((text.replace('.', "").parse().ok()?, places))
}

fn number_rule(seeds: &[(usize, String)]) -> Option<Rule> {
    let [(_, first), (_, second), ..] = seeds else { return None };
    let spots = numbers(first);
    // The number that differs between the first two; the last one when all are the same.
    let spot = spots.iter().enumerate().find(|(index, spot)| {
        numbers(second).get(*index).is_some_and(|other| first[(*spot).clone()] != second[other.clone()])
    }).map(|(index, _)| index).or(spots.len().checked_sub(1))?;
    let mut read = Vec::new();
    let mut around: Option<(String, String)> = None;
    for (_, text) in seeds {
        let range = numbers(text).get(spot)?.clone();
        let outside = (text[..range.start].to_owned(), text[range.end..].to_owned());
        if *around.get_or_insert_with(|| outside.clone()) != outside {
            return None;
        }
        let number = &text[range];
        let digits = number.trim_start_matches('-').split('.').next().unwrap_or_default();
        let width = if digits.len() > 1 && digits.starts_with('0') { digits.len() } else { 0 };
        let (value, places) = scaled(number)?;
        read.push((value, places, width));
    }
    let places = read.iter().map(|found| found.1).max()?;
    let values: Vec<i128> = read.iter().map(|(value, own, _)| value * 10_i128.pow((places - own) as u32)).collect();
    let step = values[1] - values[0];
    if values.windows(2).any(|pair| pair[1] - pair[0] != step) {
        return None;
    }
    let (before, after) = around?;
    Some(Rule::Number { before, after, start: values[0], step, places, width: read.iter().map(|found| found.2).max().unwrap_or(0) })
}

fn date_rule(seeds: &[(usize, String)]) -> Option<Rule> {
    let read: Vec<_> = seeds.iter().map(|(_, text)| read_date(text.trim())).collect::<Option<_>>()?;
    let (look, start) = read.first()?.clone();
    if read.iter().any(|(other, _)| other.parts != look.parts) {
        return None;
    }
    let dates: Vec<_> = read.iter().map(|found| found.1).collect();
    if dates.len() == 1 {
        return Some(Rule::Date { look, start, days: 1, months: 0 });
    }
    let months = |date: &(i64, i64, i64)| date.0 * 12 + date.1;
    let month_step = months(&dates[1]) - months(&dates[0]);
    if month_step != 0 && dates.iter().all(|date| date.2 == start.2) && dates.windows(2).all(|pair| months(&pair[1]) - months(&pair[0]) == month_step) {
        return Some(Rule::Date { look, start, days: 0, months: month_step });
    }
    let number = |date: &(i64, i64, i64)| day_number(date.0, date.1, date.2);
    let days = number(&dates[1]) - number(&dates[0]);
    dates.windows(2).all(|pair| number(&pair[1]) - number(&pair[0]) == days).then_some(Rule::Date { look, start, days, months: 0 })
}

fn list_rule(seeds: &[(usize, String)], lists: &[FillList]) -> Option<Rule> {
    lists.iter().find_map(|list| {
        let places: Vec<i64> = seeds.iter()
            .map(|(_, text)| list.items.iter().position(|item| item == text.trim()).map(|place| place as i64)).collect::<Option<_>>()?;
        let length = list.items.len() as i64;
        let step = match places.as_slice() {
            [_] => 1,
            [first, second, ..] => (second - first).rem_euclid(length),
            [] => return None,
        };
        // Going down a list backwards is a step of one back, not one short of a whole round.
        let step = if step * 2 > length { step - length } else { step };
        (step != 0 && places.windows(2).all(|pair| (pair[1] - pair[0] - step).rem_euclid(length) == 0))
            .then(|| Rule::List { items: list.items.clone(), start: places[0], step })
    })
}

impl Rule {
    fn find(seeds: Vec<(usize, String)>, lists: &[FillList]) -> Self {
        // One cell that is only a number repeats, as in Hangul.
        let lone_number = matches!(seeds.as_slice(), [(_, text)] if text.trim().parse::<f64>().is_ok());
        if !lone_number && let Some(rule) = date_rule(&seeds).or_else(|| list_rule(&seeds, lists)).or_else(|| number_rule(&seeds)) {
            return rule;
        }
        Self::Repeat(seeds)
    }

    /// The text in place `index` of the series, and the cell whose look it takes.
    fn text(&self, index: usize) -> Option<(String, Option<usize>)> {
        let turn = index as i64;
        Some(match self {
            Self::List { items, start, step } => (items[(start + step * turn).rem_euclid(items.len() as i64) as usize].clone(), None),
            Self::Number { before, after, start, step, places, width } => {
                let value = start.checked_add(step.checked_mul(i128::from(turn))?)?;
                let digits = format!("{:0>1$}", value.unsigned_abs(), width.max(&1) + places);
                let (whole, part) = digits.split_at(digits.len() - places);
                let sign = if value < 0 { "-" } else { "" };
                let point = if part.is_empty() { "" } else { "." };
                (format!("{before}{sign}{whole}{point}{part}{after}"), None)
            }
            Self::Date { look, start, days, months } => {
                let (year, month, day) = if *months != 0 {
                    let count = start.0 * 12 + start.1 - 1 + months * turn;
                    let (year, month) = (count.div_euclid(12), count.rem_euclid(12) + 1);
                    let next = if month == 12 { (year + 1, 1) } else { (year, month + 1) };
                    let last = day_number(next.0, next.1, 1) - day_number(year, month, 1);
                    (year, month, start.2.min(last))
                } else {
                    date_of(day_number(start.0, start.1, start.2) + days * turn)
                };
                if !(1..=9999).contains(&year) {
                    return None;
                }
                let number = |value: i64| if look.padded { format!("{value:02}") } else { value.to_string() };
                let [first, second, third] = &look.parts;
                (format!("{year:04}{first}{}{second}{}{third}", number(month), number(day)), None)
            }
            Self::Repeat(seeds) => {
                let (cell, text) = &seeds[index % seeds.len()];
                (text.clone(), Some(*cell))
            }
        })
    }
}

/// One text to put in: the cell, the text, and the cell whose look it takes.
pub(crate) type Filled = (usize, String, Option<usize>);

/// Fills the cells of `lines`, each a row or column of `(cell, text)` in reading order. A line
/// starting with text follows its own rule; one starting empty goes on with the one before.
/// `None` when the first cell is empty or nothing is left to fill.
pub(crate) fn fill(lines: &[Vec<(usize, String)>], lists: &[FillList]) -> Option<Vec<Filled>> {
    let mut rule: Option<(Rule, usize)> = None;
    let mut filled = Vec::new();
    for line in lines {
        let seeds: Vec<(usize, String)> = line.iter().take_while(|(_, text)| !text.is_empty()).cloned().collect();
        let known = seeds.len();
        if known > 0 {
            rule = Some((Rule::find(seeds, lists), known));
        }
        let (rule, next) = rule.as_mut()?;
        for (cell, _) in &line[known..] {
            let (text, like) = rule.text(*next)?;
            filled.push((*cell, text, like));
            *next += 1;
        }
    }
    (!filled.is_empty()).then_some(filled)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(cells: &[&str]) -> Vec<String> {
        let line: Vec<(usize, String)> = cells.iter().enumerate().map(|(index, text)| (index, (*text).to_owned())).collect();
        fill(&[line], &known_lists()).unwrap_or_default().into_iter().map(|filled| filled.1).collect()
    }

    #[test]
    fn lists_numbers_dates_and_repeats_go_on_as_they_began() {
        assert_eq!(run(&["월", "", ""]), ["화", "수"]);
        assert_eq!(run(&["토", "일", ""]), ["월"]);
        assert_eq!(run(&["갑", "병", "", ""]), ["무", "경"]);
        assert_eq!(run(&["11월", "12월", ""]), ["1월"]);
        assert_eq!(run(&["1", "2", "", ""]), ["3", "4"]);
        assert_eq!(run(&["7", "", ""]), ["7", "7"]);
        assert_eq!(run(&["제08호", "제09호", ""]), ["제10호"]);
        assert_eq!(run(&["1.5", "2", "", ""]), ["2.5", "3.0"]);
        assert_eq!(run(&["2026-12-30", "2026-12-31", ""]), ["2027-01-01"]);
        assert_eq!(run(&["2026-01-31", "2026-02-28", ""]), ["2026-03-28"]);
        assert_eq!(run(&["서울", "부산", "", "", ""]), ["서울", "부산", "서울"]);
        assert!(run(&["", "1"]).is_empty());
    }
}
