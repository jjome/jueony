//! 인용: saved sources (참고 문헌), the citation style, and how a citation and a bibliography
//! entry read in each style. Sources are kept per user in `%LOCALAPPDATA%\Jueony\Phrases\citations.tsv`.

use crate::profile_directory::{ProfileArea, ProfileDirectory};

/// Hangul's 참고 문헌 스타일 list.
pub(crate) const STYLES: [&str; 8] = [
    "APA : 6 판", "Chicago : 15 판", "Harvard-Anglia : 2008", "IEEE : 2006",
    "ISO690 : (name and date)", "ISO690 : (numeric)", "MLA : 7 판", "Turabian : 6 판",
];

/// 출처 종류 in Hangul's list.
pub(crate) const KINDS: [&str; 6] = ["학술 논문집", "책", "책의 섹션", "잡지 기사", "웹 사이트", "보고서"];

/// One source. `fields` follow `FIELDS`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Source {
    pub(crate) tag: String,
    pub(crate) kind: usize,
    pub(crate) fields: [String; 10],
}

/// The fields a source keeps, in the dialog's order.
pub(crate) const FIELDS: [&str; 10] = ["저자", "연도", "제목", "부 제목", "출판사", "도시", "쪽", "URL", "DOI", "설명"];

impl Source {
    fn field(&self, name: &str) -> &str {
        FIELDS.iter().position(|field| *field == name).map_or("", |index| self.fields[index].trim())
    }
}

thread_local! {
    static STYLE: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

pub(crate) fn style() -> usize {
    STYLE.get()
}

pub(crate) fn set_style(style: usize) {
    STYLE.set(style.min(STYLES.len() - 1));
}

/// A citation as it reads at the caret: `number` is the source's place in the list.
pub(crate) fn citation(source: &Source, number: usize, style: usize) -> String {
    let author = source.field("저자");
    let year = source.field("연도");
    let who = if author.is_empty() { source.field("제목") } else { author };
    match style {
        // IEEE and ISO690 numeric cite by number.
        3 | 5 => format!("[{number}]"),
        // MLA names the author only.
        6 => format!("({who})"),
        // ISO690 name and date writes the name in capitals.
        4 => format!("({}, {year})", who.to_uppercase()),
        // Chicago, Harvard and Turabian: author and year without a comma.
        1 | 2 | 7 => format!("({who} {year})"),
        _ => format!("({who}, {year})"),
    }
}

/// One bibliography line in `style`.
pub(crate) fn entry(source: &Source, number: usize, style: usize) -> String {
    let (author, year, title) = (source.field("저자"), source.field("연도"), source.field("제목"));
    let subtitle = source.field("부 제목");
    let title = if subtitle.is_empty() { title.to_owned() } else { format!("{title}: {subtitle}") };
    let publisher = [source.field("도시"), source.field("출판사")].into_iter().filter(|part| !part.is_empty()).collect::<Vec<_>>().join(": ");
    let tail = [publisher.as_str(), source.field("URL")].into_iter().filter(|part| !part.is_empty()).collect::<Vec<_>>().join(". ");
    let tail = if tail.is_empty() { String::new() } else { format!(" {tail}.") };
    match style {
        3 | 5 => format!("[{number}] {author}, \"{title},\" {year}.{tail}"),
        6 => format!("{author}. {title}.{tail} {year}."),
        _ => format!("{author}. ({year}). {title}.{tail}"),
    }
}

/// A 인용 field's command: the source's tag, kind and fields and the style it is shown in, so the
/// document keeps its sources on any PC.
pub(crate) fn field_command(source: &Source, style: usize) -> String {
    let part = |text: &str| text.replace('\\', "\\\\").replace('|', "\\|").replace(['\n', '\r', '\t'], " ");
    let mut parts = vec![part(&source.tag), source.kind.to_string(), style.to_string()];
    parts.extend(source.fields.iter().map(|field| part(field)));
    format!("CITATION {}", parts.join("|"))
}

/// The source and style a 인용 field's command holds.
pub(crate) fn field_source(command: &str) -> Option<(Source, usize)> {
    let rest = command.trim_start().strip_prefix("CITATION ")?;
    let mut parts = vec![String::new()];
    let mut chars = rest.chars();
    while let Some(ch) = chars.next() {
        match ch {
            '\\' => parts.last_mut()?.extend(chars.next()),
            '|' => parts.push(String::new()),
            ch => parts.last_mut()?.push(ch),
        }
    }
    let mut parts = parts.into_iter();
    let tag = parts.next().filter(|tag| !tag.trim().is_empty())?;
    let kind = parts.next().and_then(|kind| kind.parse().ok()).unwrap_or(0);
    let style = parts.next().and_then(|style| style.parse().ok()).unwrap_or(0);
    let mut fields: [String; 10] = Default::default();
    for (slot, value) in fields.iter_mut().zip(parts) {
        *slot = value;
    }
    Some((Source { tag, kind, fields }, usize::min(style, STYLES.len() - 1)))
}

/// A 참고 문헌 목록 field's command.
pub(crate) fn list_command(style: usize) -> String {
    format!("BIBLIOGRAPHY {style}")
}

/// The style a 참고 문헌 목록 field's command names.
pub(crate) fn list_style(command: &str) -> Option<usize> {
    command.trim().strip_prefix("BIBLIOGRAPHY ")?.trim().parse().ok().filter(|style| *style < STYLES.len())
}

fn file() -> Option<std::path::PathBuf> {
    let directory = ProfileDirectory::for_current_user(ProfileArea::Phrases).ok()?.ensure().ok()?;
    Some(directory.join("citations.tsv"))
}

fn escape(text: &str) -> String {
    text.replace('\\', "\\\\").replace('\t', "\\t").replace('\n', "\\n")
}

fn unescape(text: &str) -> String {
    text.replace("\\n", "\n").replace("\\t", "\t").replace("\\\\", "\\")
}

pub(crate) fn parse(source: &str) -> Vec<Source> {
    source.lines().filter_map(|line| {
        let mut parts = line.split('\t');
        let tag = unescape(parts.next()?);
        let kind = parts.next()?.parse().ok()?;
        let mut fields: [String; 10] = Default::default();
        for field in &mut fields {
            *field = unescape(parts.next().unwrap_or(""));
        }
        (!tag.is_empty()).then_some(Source { tag, kind, fields })
    }).collect()
}

pub(crate) fn format(sources: &[Source]) -> String {
    sources.iter().map(|source| {
        let fields: Vec<String> = source.fields.iter().map(|field| escape(field)).collect();
        format!("{}\t{}\t{}\n", escape(&source.tag), source.kind, fields.join("\t"))
    }).collect()
}

pub(crate) fn load() -> Vec<Source> {
    file().and_then(|path| std::fs::read_to_string(path).ok()).map(|text| parse(&text)).unwrap_or_default()
}

pub(crate) fn save(sources: &[Source]) -> bool {
    file().is_some_and(|path| std::fs::write(path, format(sources)).is_ok())
}

/// A tag not yet used, as Hangul suggests one: the kind's name and a number.
pub(crate) fn next_tag(sources: &[Source], kind: usize) -> String {
    let stem = KINDS[kind.min(KINDS.len() - 1)];
    (1..).map(|number| format!("{stem}{number}")).find(|tag| sources.iter().all(|source| &source.tag != tag)).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::{Source, citation, entry, format, next_tag, parse};

    fn sample() -> Source {
        let mut source = Source { tag: "책1".into(), kind: 1, ..Default::default() };
        source.fields[0] = "Kim".into();
        source.fields[1] = "2024".into();
        source.fields[2] = "Hangul Typesetting".into();
        source.fields[4] = "Jueony Press".into();
        source.fields[5] = "Seoul".into();
        source
    }

    #[test]
    fn citations_and_entries_follow_the_style_and_sources_round_trip() {
        let source = sample();
        assert_eq!(citation(&source, 1, 0), "(Kim, 2024)");
        assert_eq!(citation(&source, 2, 3), "[2]");
        assert_eq!(citation(&source, 1, 6), "(Kim)");
        assert_eq!(citation(&source, 1, 1), "(Kim 2024)");
        assert_eq!(entry(&source, 1, 0), "Kim. (2024). Hangul Typesetting. Seoul: Jueony Press.");
        assert_eq!(entry(&source, 1, 3), "[1] Kim, \"Hangul Typesetting,\" 2024. Seoul: Jueony Press.");
        let sources = vec![source.clone()];
        assert_eq!(parse(&format(&sources)), sources);
        assert_eq!(next_tag(&sources, 1), "책2");
        assert_eq!(next_tag(&sources, 0), "학술 논문집1");
    }
}
