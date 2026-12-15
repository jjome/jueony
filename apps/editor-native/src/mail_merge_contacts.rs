//! 메일 머지 만들기 › 주소록: the Windows address book. Since Windows Vista it keeps each contact
//! as an XML file (*.contact) in the user's 연락처 folder, which wab32.dll and 연락처 open; Jueony
//! reads those files directly, one record per contact.

use std::path::{Path, PathBuf};

use crate::mail_merge_data::Record;

/// The fields of an address book record: Hangul 2024's 주소록 필드 선택하기 list, in its order (12-15),
/// so a document's 주소록 fields (표시, 집_주소, …) are filled by their own names.
pub(crate) const CONTACT_FIELDS: [&str; 25] = [
    "표시", "성", "이름", "애칭", "직함", "회사", "부서", "배우자", "휴대폰", "호출기", "전자 우편",
    "집_국가/지역", "집_시/도", "집_구/군/시", "집_주소", "집_전화", "집_팩스", "집_우편 번호",
    "회사_국가/지역", "회사_시/도", "회사_구/군/시", "회사_주소", "회사_전화", "회사_팩스", "회사_우편 번호",
];

/// The user's 연락처 folder.
pub(crate) fn contacts_folder() -> Option<PathBuf> {
    std::env::var_os("USERPROFILE").map(|profile| PathBuf::from(profile).join("Contacts"))
}

/// Every *.contact file in `folder` and its subfolders (groups), in name order.
fn contact_files(folder: &Path, depth: usize, found: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(folder) else { return };
    let mut paths: Vec<PathBuf> = entries.filter_map(Result::ok).map(|entry| entry.path()).collect();
    paths.sort();
    for path in paths {
        if path.is_dir() {
            if depth < 4 {
                contact_files(&path, depth + 1, found);
            }
        } else if path.extension().is_some_and(|extension| extension.eq_ignore_ascii_case("contact")) {
            found.push(path);
        }
    }
}

/// One record per contact in `folder`; contacts that cannot be read are skipped.
pub(crate) fn read_folder(folder: &Path) -> Vec<Record> {
    let mut files = Vec::new();
    contact_files(folder, 0, &mut files);
    files.iter()
        .filter_map(|path| std::fs::read(path).ok())
        .filter_map(|bytes| crate::text_import::decode(&bytes, 0).map(|(text, _)| text))
        .filter_map(|text| contact_record(&text))
        .collect()
}

/// The first element named `name` (any namespace) under `node` with text.
fn first_text<'a>(node: roxmltree::Node<'a, 'a>, name: &str) -> Option<&'a str> {
    node.descendants().filter(|child| child.tag_name().name() == name).filter_map(|child| child.text()).map(str::trim).find(|text| !text.is_empty())
}

fn labels(node: roxmltree::Node<'_, '_>) -> Vec<String> {
    node.descendants().filter(|child| child.tag_name().name() == "Label").filter_map(|child| child.text()).map(|text| text.trim().to_ascii_lowercase()).collect()
}

/// A record from one contact file, or `None` when it is not a contact or has nothing in it.
pub(crate) fn contact_record(xml: &str) -> Option<Record> {
    let options = roxmltree::ParsingOptions { nodes_limit: 20_000, ..Default::default() };
    let document = roxmltree::Document::parse_with_options(xml, options).ok()?;
    let root = document.root_element();
    if root.tag_name().name() != "contact" {
        return None;
    }
    let name = root.descendants().find(|node| node.tag_name().name() == "Name");
    let field = |name: Option<roxmltree::Node<'_, '_>>, element: &str| name.and_then(|node| first_text(node, element)).unwrap_or_default().to_owned();
    let family = field(name, "FamilyName");
    let given = field(name, "GivenName");
    let mut shown = field(name, "FormattedName");
    if shown.is_empty() {
        shown = [family.as_str(), given.as_str()].concat();
    }
    let nickname = field(name, "NickName");
    let position = root.descendants().find(|node| node.tag_name().name() == "Position");
    let email = root.descendants().filter(|node| node.tag_name().name() == "EmailAddress")
        .find_map(|node| first_text(node, "Address")).unwrap_or_default().to_owned();
    // 배우자: a related person labelled as the spouse (`wab:Spouse`).
    let spouse = root.descendants().filter(|node| node.tag_name().name() == "Person")
        .find(|node| labels(*node).iter().any(|label| label.ends_with("spouse")))
        .and_then(|node| first_text(node, "FormattedName")).unwrap_or_default().to_owned();
    let phones: Vec<(Vec<String>, String)> = root.descendants().filter(|node| node.tag_name().name() == "PhoneNumber")
        .filter_map(|node| first_text(node, "Number").map(|number| (labels(node), number.to_owned())))
        .collect();
    let has = |labels: &[String], wanted: &str| labels.iter().any(|label| label == wanted);
    // A number is a 휴대폰, a 호출기, a 팩스 or else a 전화; 집 unless it is labelled as the company's.
    let phone = |kind: &str, business: bool| {
        phones.iter().find(|(labels, _)| {
            let own_kind = ["cellular", "pager", "fax"].into_iter().find(|own| has(labels, own)).unwrap_or("voice");
            own_kind == kind && (matches!(kind, "cellular" | "pager") || has(labels, "business") == business)
        }).map(|(_, number)| number.clone()).unwrap_or_default()
    };
    let addresses: Vec<roxmltree::Node<'_, '_>> = root.descendants().filter(|node| node.tag_name().name() == "PhysicalAddress").collect();
    let address = |business: bool| addresses.iter().find(|node| has(&labels(**node), "business") == business).copied();
    let part = |business: bool, element: &str| address(business).and_then(|node| first_text(node, element)).unwrap_or_default().to_owned();
    let values = [
        shown, family, given, nickname, field(position, "JobTitle"), field(position, "Company"), field(position, "Department"),
        spouse, phone("cellular", false), phone("pager", false), email,
        part(false, "Country"), part(false, "Region"), part(false, "Locality"), part(false, "Street"),
        phone("voice", false), phone("fax", false), part(false, "PostalCode"),
        part(true, "Country"), part(true, "Region"), part(true, "Locality"), part(true, "Street"),
        phone("voice", true), phone("fax", true), part(true, "PostalCode"),
    ];
    if values.iter().all(String::is_empty) {
        return None;
    }
    Some(CONTACT_FIELDS.iter().map(|name| (*name).to_owned()).zip(values).collect())
}

#[cfg(test)]
mod tests {
    use super::{contact_record, read_folder};

    const CONTACT: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<c:contact c:Version="1" xmlns:c="http://schemas.microsoft.com/Contact" xmlns:MSP2P="http://schemas.microsoft.com/Contact/Extended/MSP2P">
 <c:NameCollection><c:Name c:ElementID="1"><c:FormattedName>김철수</c:FormattedName><c:FamilyName>김</c:FamilyName><c:GivenName>철수</c:GivenName><c:NickName>철이</c:NickName></c:Name></c:NameCollection>
 <c:EmailAddressCollection><c:EmailAddress c:ElementID="2"><c:Type>SMTP</c:Type><c:Address>chulsoo@example.com</c:Address></c:EmailAddress></c:EmailAddressCollection>
 <c:PhoneNumberCollection>
  <c:PhoneNumber c:ElementID="3"><c:Number>010-0000-0000</c:Number><c:LabelCollection><c:Label>Cellular</c:Label></c:LabelCollection></c:PhoneNumber>
  <c:PhoneNumber c:ElementID="4"><c:Number>02-000-0000</c:Number><c:LabelCollection><c:Label>Business</c:Label><c:Label>Voice</c:Label></c:LabelCollection></c:PhoneNumber>
  <c:PhoneNumber c:ElementID="7"><c:Number>02-000-0001</c:Number><c:LabelCollection><c:Label>Business</c:Label><c:Label>Fax</c:Label></c:LabelCollection></c:PhoneNumber>
  <c:PhoneNumber c:ElementID="8"><c:Number>031-000-0000</c:Number><c:LabelCollection><c:Label>Voice</c:Label><c:Label>Personal</c:Label></c:LabelCollection></c:PhoneNumber>
  <c:PhoneNumber c:ElementID="9"><c:Number>012-000-0000</c:Number><c:LabelCollection><c:Label>Pager</c:Label></c:LabelCollection></c:PhoneNumber>
 </c:PhoneNumberCollection>
 <c:PhysicalAddressCollection><c:PhysicalAddress c:ElementID="10"><c:Country>대한민국</c:Country><c:Street>가람로 2</c:Street><c:Locality>수원시</c:Locality><c:Region>경기도</c:Region><c:PostalCode>16000</c:PostalCode><c:LabelCollection><c:Label>Personal</c:Label></c:LabelCollection></c:PhysicalAddress><c:PhysicalAddress c:ElementID="5"><c:Street>세종대로 1</c:Street><c:Locality>중구</c:Locality><c:Region>서울특별시</c:Region><c:PostalCode>04500</c:PostalCode><c:LabelCollection><c:Label>Business</c:Label></c:LabelCollection></c:PhysicalAddress></c:PhysicalAddressCollection>
 <c:PositionCollection><c:Position c:ElementID="6"><c:Company>예시 상사</c:Company><c:Department>총무부</c:Department><c:JobTitle>대리</c:JobTitle></c:Position></c:PositionCollection>
 <c:PersonCollection><c:Person c:ElementID="11"><c:FormattedName>이영희</c:FormattedName><c:LabelCollection><c:Label>wab:Spouse</c:Label></c:LabelCollection></c:Person></c:PersonCollection>
</c:contact>"#;

    #[test]
    fn a_windows_contact_becomes_a_record() {
        let record = contact_record(CONTACT).unwrap();
        let value = |name: &str| record.iter().find(|(field, _)| field == name).map(|(_, value)| value.as_str()).unwrap();
        assert_eq!(record.len(), 25);
        assert_eq!((value("표시"), value("성"), value("이름"), value("애칭")), ("김철수", "김", "철수", "철이"));
        assert_eq!(value("전자 우편"), "chulsoo@example.com");
        assert_eq!((value("휴대폰"), value("호출기"), value("배우자")), ("010-0000-0000", "012-000-0000", "이영희"));
        assert_eq!((value("회사"), value("부서"), value("직함")), ("예시 상사", "총무부", "대리"));
        assert_eq!((value("회사_전화"), value("회사_팩스"), value("집_전화"), value("집_팩스")), ("02-000-0000", "02-000-0001", "031-000-0000", ""));
        assert_eq!(
            (value("회사_국가/지역"), value("회사_시/도"), value("회사_구/군/시"), value("회사_주소"), value("회사_우편 번호")),
            ("", "서울특별시", "중구", "세종대로 1", "04500"),
        );
        assert_eq!(
            (value("집_국가/지역"), value("집_시/도"), value("집_구/군/시"), value("집_주소"), value("집_우편 번호")),
            ("대한민국", "경기도", "수원시", "가람로 2", "16000"),
        );
        assert!(contact_record("<c:group xmlns:c=\"http://schemas.microsoft.com/Contact\"/>").is_none());
        assert!(contact_record("not xml").is_none());
    }

    /// The record's fields are Hangul 2024's 주소록 fields (12-15), so a document's 주소록 fields are
    /// filled without 필드 이름 연결.
    #[test]
    fn a_record_names_its_fields_as_hanguls_address_list_does() {
        let labels: Vec<&str> = jueony_editor_native::mail_merge_address_fields().iter().map(|(label, _)| *label).collect();
        assert_eq!(labels, super::CONTACT_FIELDS);
        let record = contact_record(CONTACT).unwrap();
        let data = crate::mail_merge_records::data_fields(std::slice::from_ref(&record));
        let fields: Vec<String> = ["표시", "집_주소", "회사_우편 번호", "배우자"].iter().map(|name| (*name).to_owned()).collect();
        assert!(crate::mail_merge_records::unmatched_fields(&fields, &data).is_empty());
        let linked = crate::mail_merge_records::linked_records(&[record], &fields, &Vec::new());
        let filled: Vec<&str> = linked[0][..4].iter().map(|(_, value)| value.as_str()).collect();
        assert_eq!(filled, ["김철수", "가람로 2", "04500", "이영희"]);
    }

    #[test]
    fn a_contacts_folder_gives_one_record_per_contact() {
        let folder = tempfile::tempdir().unwrap();
        std::fs::write(folder.path().join("김철수.contact"), CONTACT).unwrap();
        std::fs::create_dir(folder.path().join("모임")).unwrap();
        std::fs::write(folder.path().join("모임").join("이영희.contact"), CONTACT.replace("김철수", "이영희")).unwrap();
        std::fs::write(folder.path().join("desktop.ini"), "[.ShellClassInfo]").unwrap();
        let records = read_folder(folder.path());
        let names: Vec<&str> = records.iter().map(|record| record[0].1.as_str()).collect();
        assert_eq!(names, vec!["김철수", "이영희"]);
        assert!(read_folder(&folder.path().join("없음")).is_empty());
    }
}
