//! 메일 머지 만들기 › 주소록: the Windows address book. Since Windows Vista it keeps each contact
//! as an XML file (*.contact) in the user's 연락처 folder, which wab32.dll and 연락처 open; Jueony
//! reads those files directly, one record per contact.

use std::path::{Path, PathBuf};

use crate::mail_merge_data::Record;

/// The fields of an address book record, in the order the record lists them.
pub(crate) const CONTACT_FIELDS: [&str; 11] =
    ["표시 이름", "성", "이름", "전자 우편", "회사", "부서", "직함", "전화", "휴대폰", "우편 번호", "주소"];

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
    let position = root.descendants().find(|node| node.tag_name().name() == "Position");
    let email = root.descendants().filter(|node| node.tag_name().name() == "EmailAddress")
        .find_map(|node| first_text(node, "Address")).unwrap_or_default().to_owned();
    let phones: Vec<(Vec<String>, String)> = root.descendants().filter(|node| node.tag_name().name() == "PhoneNumber")
        .filter_map(|node| first_text(node, "Number").map(|number| (labels(node), number.to_owned())))
        .collect();
    let mobile = phones.iter().find(|(labels, _)| labels.iter().any(|label| label == "cellular")).map(|(_, number)| number.clone()).unwrap_or_default();
    let phone = phones.iter().find(|(labels, _)| !labels.iter().any(|label| label == "cellular")).map(|(_, number)| number.clone()).unwrap_or_default();
    let addresses: Vec<roxmltree::Node<'_, '_>> = root.descendants().filter(|node| node.tag_name().name() == "PhysicalAddress").collect();
    let address = addresses.iter().find(|node| labels(**node).iter().any(|label| label == "business")).or(addresses.first()).copied();
    let part = |element: &str| address.and_then(|node| first_text(node, element)).unwrap_or_default().to_owned();
    // A Korean address reads from the largest unit down: 국가, 시·도, 시·군·구, 도로명.
    let line: Vec<String> = ["Country", "Region", "Locality", "Street"].iter().map(|element| part(element)).filter(|text| !text.is_empty()).collect();
    let values = [
        shown, family, given, email,
        field(position, "Company"), field(position, "Department"), field(position, "JobTitle"),
        phone, mobile, part("PostalCode"), line.join(" "),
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
 <c:NameCollection><c:Name c:ElementID="1"><c:FormattedName>김철수</c:FormattedName><c:FamilyName>김</c:FamilyName><c:GivenName>철수</c:GivenName></c:Name></c:NameCollection>
 <c:EmailAddressCollection><c:EmailAddress c:ElementID="2"><c:Type>SMTP</c:Type><c:Address>chulsoo@example.com</c:Address></c:EmailAddress></c:EmailAddressCollection>
 <c:PhoneNumberCollection>
  <c:PhoneNumber c:ElementID="3"><c:Number>010-0000-0000</c:Number><c:LabelCollection><c:Label>Cellular</c:Label></c:LabelCollection></c:PhoneNumber>
  <c:PhoneNumber c:ElementID="4"><c:Number>02-000-0000</c:Number><c:LabelCollection><c:Label>Business</c:Label><c:Label>Voice</c:Label></c:LabelCollection></c:PhoneNumber>
 </c:PhoneNumberCollection>
 <c:PhysicalAddressCollection><c:PhysicalAddress c:ElementID="5"><c:Street>세종대로 1</c:Street><c:Locality>중구</c:Locality><c:Region>서울특별시</c:Region><c:PostalCode>04500</c:PostalCode><c:LabelCollection><c:Label>Business</c:Label></c:LabelCollection></c:PhysicalAddress></c:PhysicalAddressCollection>
 <c:PositionCollection><c:Position c:ElementID="6"><c:Company>예시 상사</c:Company><c:Department>총무부</c:Department><c:JobTitle>대리</c:JobTitle></c:Position></c:PositionCollection>
</c:contact>"#;

    #[test]
    fn a_windows_contact_becomes_a_record() {
        let record = contact_record(CONTACT).unwrap();
        let value = |name: &str| record.iter().find(|(field, _)| field == name).map(|(_, value)| value.as_str()).unwrap();
        assert_eq!(value("표시 이름"), "김철수");
        assert_eq!((value("성"), value("이름")), ("김", "철수"));
        assert_eq!(value("전자 우편"), "chulsoo@example.com");
        assert_eq!((value("전화"), value("휴대폰")), ("02-000-0000", "010-0000-0000"));
        assert_eq!((value("회사"), value("부서"), value("직함")), ("예시 상사", "총무부", "대리"));
        assert_eq!((value("우편 번호"), value("주소")), ("04500", "서울특별시 중구 세종대로 1"));
        assert!(contact_record("<c:group xmlns:c=\"http://schemas.microsoft.com/Contact\"/>").is_none());
        assert!(contact_record("not xml").is_none());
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
