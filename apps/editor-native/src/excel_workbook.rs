use std::{collections::{BTreeMap, BTreeSet}, io::{Cursor, Read}};

use roxmltree::{Document, Node, ParsingOptions};
use zip::ZipArchive;

use super::TemporaryReferenceError;
use TemporaryReferenceError::InvalidExcelDocument;

const MAIN_NS: &str = "http://schemas.openxmlformats.org/spreadsheetml/2006/main";
const STRICT_MAIN_NS: &str = "http://purl.oclc.org/ooxml/spreadsheetml/main";
const REL_NS: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
const STRICT_REL_NS: &str = "http://purl.oclc.org/ooxml/officeDocument/relationships";
const PACKAGE_REL_NS: &str = "http://schemas.openxmlformats.org/package/2006/relationships";
const CONTENT_TYPE_NS: &str = "http://schemas.openxmlformats.org/package/2006/content-types";
const WORKBOOK_TYPE: &str = "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet.main+xml";
const MAX_PART_BYTES: usize = 16 * 1024 * 1024;
const MAX_XML_BYTES: usize = 32 * 1024 * 1024;
const MAX_TEXT_BYTES: usize = 16 * 1024 * 1024;
const MAX_SHEETS: usize = 128;
const MAX_CELLS: usize = 65_536;

pub(super) type Sheet = BTreeMap<String, String>;
type ExcelResult<T> = Result<T, TemporaryReferenceError>;

struct Relationship<'a> {
    kind: &'a str,
    target: &'a str,
    internal: bool,
}

struct Budget {
    xml: usize,
    cells: usize,
    text: usize,
}

struct DateStyles {
    date_1904: bool,
    simple_dates: Vec<bool>,
}

impl DateStyles {
    fn format(&self, cell: Node<'_, '_>, serial: &str) -> Option<String> {
        let style = cell.attribute("s").unwrap_or("0").parse::<usize>().ok()?;
        if !self.simple_dates.get(style).copied().unwrap_or(false) {
            return None;
        }
        serial_date(serial, self.date_1904)
    }
}

fn serial_date(serial: &str, date_1904: bool) -> Option<String> {
    let serial = serial.parse::<u32>().ok()?;
    let (epoch, offset) = match (date_1904, serial) {
        (true, day) => (1904, day),
        // Excel's 1900 epoch includes a fictitious leap day. Keep that value raw.
        (false, 0 | 60) => return None,
        (false, day) => (1900, day - 1 - u32::from(day > 60)),
    };
    let day = days_before_year(epoch).checked_add(offset)?;
    if day >= days_before_year(10_000) {
        return None;
    }
    let (mut year, mut end) = (epoch, 10_000);
    while year + 1 < end {
        let middle = (year + end) / 2;
        if days_before_year(middle) <= day {
            year = middle;
        } else {
            end = middle;
        }
    }
    let leap = days_before_year(year + 1) - days_before_year(year) == 366;
    let mut within_year = day - days_before_year(year);
    for (index, length) in [31, 28 + u32::from(leap), 31, 30, 31, 30, 31, 31, 30, 31, 30, 31].into_iter().enumerate() {
        if within_year < length {
            return Some(format!("{year:04}-{:02}-{:02}", index + 1, within_year + 1));
        }
        within_year -= length;
    }
    None
}

fn days_before_year(year: u32) -> u32 {
    let prior = year - 1;
    365 * prior + prior / 4 - prior / 100 + prior / 400
}

pub(super) fn extract(bytes: &[u8]) -> ExcelResult<BTreeMap<String, Sheet>> {
    let mut zip = ZipArchive::new(Cursor::new(bytes)).map_err(|_| InvalidExcelDocument)?;
    let mut budget = Budget { xml: MAX_XML_BYTES, cells: MAX_CELLS, text: MAX_TEXT_BYTES };
    let types = read_part(&mut zip, "[Content_Types].xml", &mut budget.xml)?;
    let types = parse(&types)?;
    let root = types.root_element();
    if !root.has_tag_name((CONTENT_TYPE_NS, "Types")) || root.children().filter(|node| {
        node.has_tag_name((CONTENT_TYPE_NS, "Override"))
            && node.attribute("PartName") == Some("/xl/workbook.xml")
            && node.attribute("ContentType") == Some(WORKBOOK_TYPE)
    }).count() != 1 {
        return Err(InvalidExcelDocument);
    }
    let root_relationships = read_part(&mut zip, "_rels/.rels", &mut budget.xml)?;
    let root_relationships = parse(&root_relationships)?;
    let mut office_document = get_relationships(&root_relationships)?;
    office_document.retain(|_, rel| relation_is(rel.kind, "officeDocument"));
    if office_document.len() != 1 || !office_document.values().all(|rel| {
        rel.internal && matches!(rel.target, "xl/workbook.xml" | "/xl/workbook.xml")
    }) {
        return Err(InvalidExcelDocument);
    }
    let workbook = read_part(&mut zip, "xl/workbook.xml", &mut budget.xml)?;
    let workbook = parse(&workbook)?;
    let root = workbook.root_element();
    let ns = root.tag_name().namespace().filter(|ns| matches!(*ns, MAIN_NS | STRICT_MAIN_NS))
        .ok_or(InvalidExcelDocument)?;
    let sheets = child(root, ns, "sheets").filter(|_| root.has_tag_name((ns, "workbook")))
        .ok_or(InvalidExcelDocument)?;
    let relationships = read_part(&mut zip, "xl/_rels/workbook.xml.rels", &mut budget.xml)?;
    let rel_document = parse(&relationships)?;
    let relationships = get_relationships(&rel_document)?;

    let mut string_tables = relationships.values().filter(|rel| relation_is(rel.kind, "sharedStrings"));
    let shared = match string_tables.next() {
        Some(rel) if string_tables.next().is_none() => {
            let xml = read_part(&mut zip, &internal_part(rel)?, &mut budget.xml)?;
            let document = parse(&xml)?;
            let root = document.root_element();
            if !root.has_tag_name((ns, "sst")) {
                return Err(InvalidExcelDocument);
            }
            root.children().filter(|node| node.has_tag_name((ns, "si")))
                .map(|item| rich_string(item, ns)).collect::<Vec<_>>()
        }
        Some(_) => return Err(InvalidExcelDocument),
        None => Vec::new(),
    };

    let epoch = child(root, ns, "workbookPr").and_then(|properties| properties.attribute("date1904"));
    let dates = date_styles(&mut zip, &relationships, ns, epoch, &mut budget.xml)?;

    let mut output = BTreeMap::new();
    let mut targets = BTreeSet::new();
    let mut names = BTreeSet::new();
    for sheet in sheets.children().filter(|node| node.has_tag_name((ns, "sheet"))) {
        let name = sheet.attribute("name").filter(|name| valid_sheet_name(name)).ok_or(InvalidExcelDocument)?;
        let id = sheet.attribute((REL_NS, "id")).or_else(|| sheet.attribute((STRICT_REL_NS, "id")))
            .ok_or(InvalidExcelDocument)?;
        let relationship = relationships.get(id).filter(|rel| relation_is(rel.kind, "worksheet"))
            .ok_or(InvalidExcelDocument)?;
        let target = internal_part(relationship)?;
        if names.len() == MAX_SHEETS || !names.insert(name.to_lowercase()) || !targets.insert(target.clone()) {
            return Err(InvalidExcelDocument);
        }
        match sheet.attribute("state") {
            Some("hidden" | "veryHidden") => continue,
            None | Some("visible") => {}
            _ => return Err(InvalidExcelDocument),
        }
        let xml = read_part(&mut zip, &target, &mut budget.xml)?;
        let document = parse(&xml)?;
        output.insert(name.to_owned(), extract_sheet(&document, ns, &shared, dates.as_ref(), &mut budget)?);
    }
    if output.is_empty() {
        return Err(InvalidExcelDocument);
    }
    Ok(output)
}

pub(super) fn check_original_package(bytes: &[u8]) -> Result<(), String> {
    let mut zip = ZipArchive::new(Cursor::new(bytes)).map_err(|error| error.to_string())?;
    for name in zip.file_names() {
        let name = name.to_ascii_lowercase();
        if name.contains("vbaproject") || name.starts_with("xl/macrosheets/") {
            return Err("매크로가 포함된 통합 문서는 원본 확인을 지원하지 않습니다.".into());
        }
        if name.starts_with("xl/externallinks/") || name == "xl/connections.xml" || name.starts_with("xl/querytables/") {
            return Err("외부 연결이 있는 통합 문서는 원본 확인을 지원하지 않습니다.".into());
        }
    }
    let mut budget = MAX_PART_BYTES;
    let relationships = read_part(&mut zip, "xl/_rels/workbook.xml.rels", &mut budget)
        .map_err(|error| error.to_string())?;
    let document = parse(&relationships).map_err(|error| error.to_string())?;
    for rel in get_relationships(&document).map_err(|error| error.to_string())?.values() {
        if relation_is(rel.kind, "vbaProject") || relation_is(rel.kind, "xlMacrosheet") {
            return Err("매크로가 포함된 통합 문서는 원본 확인을 지원하지 않습니다.".into());
        }
        if !rel.internal || relation_is(rel.kind, "externalLink") || relation_is(rel.kind, "connections") {
            return Err("외부 연결이 있는 통합 문서는 원본 확인을 지원하지 않습니다.".into());
        }
    }
    Ok(())
}

fn read_part(zip: &mut ZipArchive<Cursor<&[u8]>>, path: &str, remaining: &mut usize) -> ExcelResult<String> {
    let file = zip.by_name(path).map_err(|_| InvalidExcelDocument)?;
    let limit = MAX_PART_BYTES.min(*remaining);
    if file.size() > limit as u64 {
        return Err(InvalidExcelDocument);
    }
    let mut text = String::new();
    file.take(limit as u64 + 1).read_to_string(&mut text).map_err(|_| InvalidExcelDocument)?;
    if text.len() > limit {
        return Err(InvalidExcelDocument);
    }
    *remaining -= text.len();
    Ok(text)
}

fn parse(xml: &str) -> ExcelResult<Document<'_>> {
    Document::parse_with_options(xml, ParsingOptions { nodes_limit: 500_000, ..ParsingOptions::default() })
        .map_err(|_| InvalidExcelDocument)
}

fn get_relationships<'a>(doc: &'a Document<'_>) -> ExcelResult<BTreeMap<&'a str, Relationship<'a>>> {
    let root = doc.root_element();
    if !root.has_tag_name((PACKAGE_REL_NS, "Relationships")) {
        return Err(InvalidExcelDocument);
    }
    let mut output = BTreeMap::new();
    for item in root.children().filter(|node| node.has_tag_name((PACKAGE_REL_NS, "Relationship"))) {
        let id = item.attribute("Id").ok_or(InvalidExcelDocument)?;
        let kind = item.attribute("Type").ok_or(InvalidExcelDocument)?;
        let target = item.attribute("Target").ok_or(InvalidExcelDocument)?;
        let internal = matches!(item.attribute("TargetMode"), None | Some("Internal"));
        if output.insert(id, Relationship { kind, target, internal }).is_some() {
            return Err(InvalidExcelDocument);
        }
    }
    Ok(output)
}

fn relation_is(relation: &str, kind: &str) -> bool {
    relation.rsplit_once('/').is_some_and(|(ns, name)| name == kind && matches!(ns, REL_NS | STRICT_REL_NS))
}

fn internal_part(relation: &Relationship<'_>) -> ExcelResult<String> {
    let target = relation.target;
    let absolute = target.starts_with('/');
    let target = target.strip_prefix('/').unwrap_or(target);
    if !relation.internal || target.len() > 512 || target.contains(['\\', ':', '#', '?', '%'])
        || target.split('/').any(|part| part.is_empty() || matches!(part, "." | "..") || part.chars().any(char::is_control))
        || (absolute && !target.starts_with("xl/"))
    {
        return Err(InvalidExcelDocument);
    }
    Ok(if absolute { target.to_owned() } else { format!("xl/{target}") })
}

fn date_styles(
    zip: &mut ZipArchive<Cursor<&[u8]>>, relationships: &BTreeMap<&str, Relationship<'_>>,
    ns: &str, epoch: Option<&str>, remaining: &mut usize,
) -> ExcelResult<Option<DateStyles>> {
    let date_1904 = match epoch {
        None | Some("0" | "false") => false,
        Some("1" | "true") => true,
        Some(_) => return Ok(None),
    };
    let mut styles = relationships.values().filter(|rel| relation_is(rel.kind, "styles"));
    let Some(style) = styles.next() else { return Ok(None) };
    if styles.next().is_some() {
        return Err(InvalidExcelDocument);
    }
    let xml = read_part(zip, &internal_part(style)?, remaining)?;
    let document = parse(&xml)?;
    let root = document.root_element();
    if !root.has_tag_name((ns, "styleSheet")) {
        return Err(InvalidExcelDocument);
    }
    let custom_date = root.children().filter(|node| node.has_tag_name((ns, "numFmts")))
        .flat_map(|formats| formats.children())
        .any(|format| format.has_tag_name((ns, "numFmt")) && format.attribute("numFmtId") == Some("14"));
    let mut formats = root.children().filter(|node| node.has_tag_name((ns, "cellXfs")));
    let Some(formats_table) = formats.next() else { return Ok(None) };
    if custom_date || formats.next().is_some() {
        return Ok(None);
    }
    let simple_dates = formats_table.children().filter(|style| style.has_tag_name((ns, "xf")))
        .map(|style| style.attribute("numFmtId") == Some("14")
            && matches!(style.attribute("applyNumberFormat"), None | Some("1" | "true")))
        .collect();
    Ok(Some(DateStyles { date_1904, simple_dates }))
}

fn extract_sheet(
    document: &Document<'_>, ns: &str, shared: &[String], dates: Option<&DateStyles>, budget: &mut Budget,
) -> ExcelResult<Sheet> {
    let root = document.root_element();
    let data = child(root, ns, "sheetData").filter(|_| root.has_tag_name((ns, "worksheet")))
        .ok_or(InvalidExcelDocument)?;
    let mut values = BTreeMap::new();
    let mut addresses = BTreeSet::new();
    for row in data.children().filter(|node| node.has_tag_name((ns, "row"))) {
        for cell in row.children().filter(|node| node.has_tag_name((ns, "c"))) {
            budget.cells = budget.cells.checked_sub(1).ok_or(InvalidExcelDocument)?;
            let address = cell.attribute("r").filter(|address| valid_address(address))
                .ok_or(InvalidExcelDocument)?;
            let row_number = address.trim_start_matches(|c: char| c.is_ascii_uppercase());
            if row.attribute("r").is_some_and(|row| row != row_number) || !addresses.insert(address) {
                return Err(InvalidExcelDocument);
            }
            if let Some(value) = cell_value(cell, ns, shared, dates)? {
                budget.text = budget.text.checked_sub(value.len()).ok_or(InvalidExcelDocument)?;
                if !value.is_empty() {
                    values.insert(address.to_owned(), value);
                }
            }
        }
    }
    Ok(values)
}

fn cell_value(
    cell: Node<'_, '_>, ns: &str, shared: &[String], dates: Option<&DateStyles>,
) -> ExcelResult<Option<String>> {
    if child(cell, ns, "f").is_some() {
        return Ok(None);
    }
    let value = child(cell, ns, "v").map(xml_text);
    let kind = cell.attribute("t").unwrap_or("n");
    match kind {
        "inlineStr" => Ok(child(cell, ns, "is").map(|node| rich_string(node, ns))),
        "s" => match value {
            Some(index) => index.parse::<usize>().ok().and_then(|index| shared.get(index))
                .cloned().map(Some).ok_or(InvalidExcelDocument),
            None => Ok(None),
        },
        "str" | "d" => Ok(value),
        "b" if value.as_deref().is_none_or(|value| matches!(value, "0" | "1")) => Ok(value),
        "n" if value.as_deref().is_none_or(|value| value.parse::<f64>().is_ok_and(f64::is_finite)) =>
            Ok(value.map(|raw| dates.and_then(|styles| styles.format(cell, &raw)).unwrap_or(raw))),
        "e" => Ok(None),
        _ => Err(InvalidExcelDocument),
    }
}

fn child<'a, 'input>(node: Node<'a, 'input>, ns: &str, name: &str) -> Option<Node<'a, 'input>> {
    node.children().find(|child| child.has_tag_name((ns, name)))
}

fn xml_text(node: Node<'_, '_>) -> String {
    node.children().filter(Node::is_text).filter_map(|node| node.text()).collect()
}

fn rich_string(node: Node<'_, '_>, ns: &str) -> String {
    node.children().filter_map(|item| {
        if item.has_tag_name((ns, "t")) {
            Some(xml_text(item))
        } else if item.has_tag_name((ns, "r")) {
            child(item, ns, "t").map(xml_text)
        } else {
            None
        }
    }).collect()
}

fn valid_sheet_name(name: &str) -> bool {
    !name.is_empty() && name.encode_utf16().count() <= 31
        && !name.contains(['[', ']', ':', '*', '?', '/', '\\']) && !name.chars().any(char::is_control)
}

pub(super) fn valid_address(address: &str) -> bool {
    address_position(address).is_some()
}

pub(super) fn address_position(address: &str) -> Option<(u32, u32)> {
    let column_len = address.bytes().take_while(u8::is_ascii_uppercase).count();
    if !(1..=3).contains(&column_len) {
        return None;
    }
    let (column, row) = address.split_at(column_len);
    let column = column.bytes().fold(0u32, |acc, byte| acc * 26 + u32::from(byte - b'A' + 1));
    if column > 16_384 || row.starts_with('0') || !row.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    let row = row.parse::<u32>().ok().filter(|row| (1..=1_048_576).contains(row))?;
    Some((row, column))
}
