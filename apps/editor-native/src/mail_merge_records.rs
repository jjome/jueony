//! 메일 머지 만들기's 주소록 레코드 선택 and 필드 이름 연결, as Hangul 2024 runs them after 만들기:
//! which records go into the merge, and which data field fills each of the document's fields.
//! A document field takes the data field of the same name, else the data field its number names
//! (Hangul's 번호 필드, counted from 1), else the data field 필드 이름 연결 connected it to.

use crate::mail_merge_data::Record;
use crate::mail_merge_dialog::MergeSource;

/// Whether Hangul shows 주소록 레코드 선택: for 주소록, 한셀/엑셀 and DBF data, not for a Hangul
/// data file.
pub(crate) fn asks_for_records(source: &MergeSource) -> bool {
    !matches!(source, MergeSource::Hangul(_))
}

/// The records at `chosen` (indexes into `records`), in the data's order, each once.
pub(crate) fn chosen_records(records: &[Record], chosen: &[usize]) -> Vec<Record> {
    let mut chosen: Vec<usize> = chosen.iter().copied().filter(|index| *index < records.len()).collect();
    chosen.sort_unstable();
    chosen.dedup();
    chosen.into_iter().map(|index| records[index].clone()).collect()
}

/// The data's field names in order: the first record's, then any a later record adds.
pub(crate) fn data_fields(records: &[Record]) -> Vec<String> {
    let mut names: Vec<String> = Vec::new();
    for (name, _) in records.iter().flatten() {
        let name = name.trim();
        if !name.is_empty() && !names.iter().any(|known| known == name) {
            names.push(name.to_owned());
        }
    }
    names
}

/// A record's row in 주소록 레코드 목록: its value for each data field, in `fields` order.
pub(crate) fn record_row(record: &Record, fields: &[String]) -> Vec<String> {
    fields.iter().map(|field| value_of(record, field).to_owned()).collect()
}

fn value_of<'a>(record: &'a Record, field: &str) -> &'a str {
    record.iter().find(|(name, _)| name.trim() == field).map_or("", |(_, value)| value.as_str())
}

/// The data field a document field takes by itself: the same name, else its number.
fn own_field<'a>(field: &str, data: &'a [String]) -> Option<&'a str> {
    let field = field.trim();
    data.iter().find(|name| name.as_str() == field)
        .or_else(|| data.get(field.parse::<usize>().ok()?.checked_sub(1)?))
        .map(String::as_str)
}

/// Each document field once, in document order.
fn distinct(fields: &[String]) -> Vec<&str> {
    let mut seen: Vec<&str> = Vec::new();
    for field in fields {
        let field = field.trim();
        if !field.is_empty() && !seen.contains(&field) {
            seen.push(field);
        }
    }
    seen
}

/// The document's fields no data field fills by itself: what 필드 이름 연결 asks about.
pub(crate) fn unmatched_fields(fields: &[String], data: &[String]) -> Vec<String> {
    distinct(fields).into_iter().filter(|field| own_field(field, data).is_none()).map(str::to_owned).collect()
}

/// 필드 이름 연결's answer: (document field, data field) pairs.
pub(crate) type FieldLinks = Vec<(String, String)>;

/// The data field that fills `field`, or `None` when it stays empty.
pub(crate) fn source_field<'a>(field: &str, data: &'a [String], links: &'a FieldLinks) -> Option<&'a str> {
    own_field(field, data).or_else(|| {
        let field = field.trim();
        links.iter().find(|(linked, _)| linked == field).map(|(_, source)| source.as_str()).filter(|source| data.iter().any(|name| name == source))
    })
}

/// The records `Document::mail_merge` gets: each document field first, filled from its data
/// field, then the record's own fields (메일's 주소 필드 names a data field).
pub(crate) fn linked_records(records: &[Record], fields: &[String], links: &FieldLinks) -> Vec<Record> {
    let data = data_fields(records);
    let fields = distinct(fields);
    records.iter().map(|record| {
        let mut linked: Record = fields.iter().map(|field| {
            let value = source_field(field, &data, links).map_or("", |source| value_of(record, source));
            ((*field).to_owned(), value.to_owned())
        }).collect();
        linked.extend(record.iter().cloned());
        linked
    }).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn record(pairs: &[(&str, &str)]) -> Record {
        pairs.iter().map(|(name, value)| ((*name).to_owned(), (*value).to_owned())).collect()
    }

    fn people() -> Vec<Record> {
        vec![
            record(&[("NAME", "김가람"), ("PHONE", "010-1111"), ("ADDR", "서울")]),
            record(&[("NAME", "이나래"), ("PHONE", "010-2222"), ("ADDR", "부산")]),
            record(&[("NAME", "박다솜"), ("PHONE", "010-3333"), ("ADDR", "대전")]),
        ]
    }

    fn strings(names: &[&str]) -> Vec<String> {
        names.iter().map(|name| (*name).to_owned()).collect()
    }

    #[test]
    fn record_selection_keeps_the_chosen_records_in_data_order() {
        assert!(asks_for_records(&MergeSource::AddressBook));
        assert!(asks_for_records(&MergeSource::Sheet(PathBuf::from("a.csv"))));
        assert!(asks_for_records(&MergeSource::Dbf { path: PathBuf::from("a.dbf"), code: 0 }));
        assert!(!asks_for_records(&MergeSource::Hangul(PathBuf::from("a.hwp"))), "a Hangul data file merges every record");
        let records = people();
        let chosen = chosen_records(&records, &[2, 0, 2, 9]);
        assert_eq!(chosen, vec![records[0].clone(), records[2].clone()], "sorted, once each, out-of-range dropped");
        assert!(chosen_records(&records, &[]).is_empty());
        let fields = data_fields(&records);
        assert_eq!(fields, strings(&["NAME", "PHONE", "ADDR"]));
        assert_eq!(record_row(&records[1], &fields), strings(&["이나래", "010-2222", "부산"]));
        let ragged = vec![record(&[("NAME", "가")]), record(&[("NAME", "나"), ("메일", "a@b")])];
        assert_eq!(data_fields(&ragged), strings(&["NAME", "메일"]));
        assert_eq!(record_row(&ragged[0], &data_fields(&ragged)), strings(&["가", ""]));
    }

    #[test]
    fn field_links_fill_the_fields_the_data_does_not_name() {
        let records = people();
        let data = data_fields(&records);
        let fields = strings(&["이름", "PHONE", "3", "이름", "직위"]);
        assert_eq!(unmatched_fields(&fields, &data), strings(&["이름", "직위"]), "PHONE by name, 3 by number");
        assert!(unmatched_fields(&strings(&["NAME", "1", "4"]), &data) == strings(&["4"]), "only three data fields");
        let links: FieldLinks = vec![("이름".into(), "NAME".into()), ("직위".into(), "없음".into())];
        assert_eq!(source_field("이름", &data, &links), Some("NAME"));
        assert_eq!(source_field("직위", &data, &links), None, "a link to a field the data lacks");
        let merged = linked_records(&records, &fields, &links);
        assert_eq!(merged.len(), 3);
        let first: Vec<(&str, &str)> = merged[1].iter().map(|(name, value)| (name.as_str(), value.as_str())).collect();
        assert_eq!(&first[..4], &[("이름", "이나래"), ("PHONE", "010-2222"), ("3", "부산"), ("직위", "")]);
        assert!(first[4..].contains(&("ADDR", "부산")), "the record's own fields follow for 주소 필드");
    }

    #[test]
    fn linked_records_merge_into_the_document() {
        /// "{{field}}님": the merged text for the chosen record.
        fn merged_line(field: &str, links: &FieldLinks) -> (Vec<String>, Vec<String>) {
            let mut preview = crate::preview::Preview::new().unwrap();
            preview.insert_mail_merge_field(field).unwrap();
            assert!(preview.insert_character('님'));
            let records = chosen_records(&people(), &[1]);
            let fields = preview.mail_merge_fields();
            let unmatched = unmatched_fields(&fields, &data_fields(&records));
            let merged = preview.mail_merge(&linked_records(&records, &fields, links), true).unwrap();
            (unmatched, preview.document_lines(&merged).unwrap())
        }
        let (unmatched, lines) = merged_line("이름", &vec![("이름".into(), "NAME".into())]);
        assert_eq!(unmatched, strings(&["이름"]), "필드 이름 연결 asks about it");
        assert!(lines.iter().any(|line| line.contains("이나래님")), "{lines:?}");
        let (unmatched, lines) = merged_line("2", &Vec::new());
        assert!(unmatched.is_empty(), "field 2 is the second data field");
        assert!(lines.iter().any(|line| line.contains("010-2222님")), "{lines:?}");
    }
}
