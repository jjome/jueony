//! 메일 머지 만들기's data: records read from a CSV file (first row: field names) or from a
//! Hangul data file, whose lines (or paragraphs) give the field count, then each record's
//! values one per line; its fields go by number.

/// A field name 메일 머지 필드 넣기 takes (the wrapper checks the same rule): some text without
/// line breaks, tabs or braces, at most 64 characters.
pub(crate) fn valid_field_name(name: &str) -> bool {
    let name = name.trim();
    !name.is_empty() && name.chars().count() <= 64 && !name.chars().any(|ch| ch.is_control() || ch == '{' || ch == '}')
}

/// One record: (field name, value) pairs.
pub(crate) type Record = Vec<(String, String)>;

/// Records from comma-separated text; the first row names the fields. Quoted values may hold
/// commas, doubled quotes and line breaks.
pub(crate) fn from_csv(text: &str) -> Option<Vec<Record>> {
    let rows = csv_rows(text);
    let (names, values) = rows.split_first()?;
    let names: Vec<String> = names.iter().map(|name| name.trim().to_owned()).collect();
    if names.iter().all(String::is_empty) {
        return None;
    }
    let records: Vec<Record> = values.iter()
        .filter(|row| row.iter().any(|value| !value.trim().is_empty()))
        .map(|row| names.iter().cloned().zip(row.iter().cloned().chain(std::iter::repeat(String::new()))).collect())
        .collect();
    (!records.is_empty()).then_some(records)
}

fn csv_rows(text: &str) -> Vec<Vec<String>> {
    let mut rows = Vec::new();
    let mut row = Vec::new();
    let mut value = String::new();
    let mut quoted = false;
    let mut chars = text.chars().peekable();
    while let Some(ch) = chars.next() {
        match (quoted, ch) {
            (true, '"') if chars.peek() == Some(&'"') => {
                value.push('"');
                chars.next();
            }
            (true, '"') => quoted = false,
            (true, _) => value.push(ch),
            (false, '"') if value.is_empty() => quoted = true,
            (false, ',') => row.push(std::mem::take(&mut value)),
            (false, '\r') => {}
            (false, '\n') => {
                row.push(std::mem::take(&mut value));
                rows.push(std::mem::take(&mut row));
            }
            (false, _) => value.push(ch),
        }
    }
    if !value.is_empty() || !row.is_empty() {
        row.push(value);
        rows.push(row);
    }
    rows
}

/// Records from Hangul's data layout: the field count, then the values, one per line (or
/// paragraph), `count` lines to a record. Hangul's help names the fields by number only, so
/// they are called "1", "2" and so on, which is what 메일 머지 필드 넣기 takes for them.
pub(crate) fn from_lines(lines: &[String]) -> Option<Vec<Record>> {
    let mut lines = lines.iter().map(|line| line.trim_end_matches('\r'));
    let count: usize = lines.next()?.trim().parse().ok().filter(|count| (1..=255).contains(count))?;
    let names: Vec<String> = (1..=count).map(|number| number.to_string()).collect();
    let values: Vec<&str> = lines.collect();
    let records: Vec<Record> = values.chunks(count)
        .filter(|chunk| chunk.iter().any(|value| !value.trim().is_empty()))
        .map(|chunk| names.iter().cloned().zip(chunk.iter().map(|value| (*value).to_owned()).chain(std::iter::repeat(String::new()))).collect())
        .collect();
    (!records.is_empty()).then_some(records)
}

/// Records from a text file: Hangul's layout when its first line is a number, else CSV.
pub(crate) fn from_text(text: &str) -> Option<Vec<Record>> {
    let lines: Vec<String> = text.lines().map(str::to_owned).collect();
    let numbered = lines.first().is_some_and(|line| line.trim().parse::<usize>().is_ok());
    if numbered { from_lines(&lines) } else { from_csv(text) }
}

#[cfg(test)]
mod tests {
    use super::{from_csv, from_lines, from_text};

    fn pairs(record: &[(String, String)]) -> Vec<(&str, &str)> {
        record.iter().map(|(name, value)| (name.as_str(), value.as_str())).collect()
    }

    #[test]
    fn csv_and_hangul_layouts_give_the_same_records() {
        let csv = "이름,주소\r\n김철수,\"서울, 종로\"\r\n이영희,\"부산 \"\"해운대\"\"\"\r\n\r\n";
        let records = from_csv(csv).unwrap();
        assert_eq!(records.len(), 2);
        assert_eq!(pairs(&records[0]), vec![("이름", "김철수"), ("주소", "서울, 종로")]);
        assert_eq!(pairs(&records[1]), vec![("이름", "이영희"), ("주소", "부산 \"해운대\"")]);
        // Hangul's layout: the field count, then the values; fields go by number.
        let lines: Vec<String> = ["2", "김철수", "서울", "이영희"].iter().map(|line| (*line).to_owned()).collect();
        let records = from_lines(&lines).unwrap();
        assert_eq!(pairs(&records[0]), vec![("1", "김철수"), ("2", "서울")]);
        assert_eq!(pairs(&records[1]), vec![("1", "이영희"), ("2", "")], "a short last record");
        assert_eq!(from_text("2\n김철수\n서울\n이영희\n부산\n").unwrap().len(), 2);
        assert_eq!(from_text("이름\n김철수\n").unwrap().len(), 1, "one-column CSV");
        assert!(from_csv("").is_none());
        assert!(from_lines(&["0".to_owned()]).is_none());
    }
}
