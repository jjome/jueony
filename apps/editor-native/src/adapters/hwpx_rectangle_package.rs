//! Raw package verification for the supported HWPX rectangle cut.
use std::{collections::BTreeMap, io::{Cursor, Read}, ops::Range};
use crate::DocumentError;

const SECTION: &str = "Contents/section0.xml";
const SETTINGS: &str = "settings.xml";
const HP: &str = "http://www.hancom.co.kr/hwpml/2011/paragraph";
const HA: &str = "http://www.hancom.co.kr/hwpml/2011/app";
pub(super) const ZIP_LIMIT: u64 = 16 * 1024 * 1024;
const PARTS: &[&str] = &[
    "mimetype", "version.xml", "Contents/header.xml", SECTION,
    "Preview/PrvText.txt", "Preview/PrvImage.png", SETTINGS,
    "META-INF/container.rdf", "Contents/content.hpf", "META-INF/jueony-summary-properties-v1.json",
    "META-INF/container.xml", "META-INF/manifest.xml", "META-INF/rhwp-hwp5-origin",
];
const UNSUPPORTED: DocumentError = DocumentError::Unsupported;

#[derive(PartialEq, Eq)]
pub(super) struct RectanglePackage(BTreeMap<String, Vec<u8>>);

impl RectanglePackage {
    pub(super) fn read(bytes: &[u8]) -> Result<Self, DocumentError> {
        if bytes.len() as u64 > ZIP_LIMIT {
            return Err(UNSUPPORTED);
        }
        let mut zip = zip::ZipArchive::new(Cursor::new(bytes)).map_err(|_| UNSUPPORTED)?;
        if zip.len() > PARTS.len() {
            return Err(UNSUPPORTED);
        }
        let mut parts = BTreeMap::new();
        let mut total = 0u64;
        for index in 0..zip.len() {
            let mut entry = zip.by_index(index).map_err(|_| UNSUPPORTED)?;
            let name = entry.name().to_owned();
            if entry.is_dir() || !PARTS.contains(&name.as_str()) {
                return Err(UNSUPPORTED);
            }
            let size = entry.size();
            total = total.checked_add(size).filter(|&value| value <= ZIP_LIMIT).ok_or(UNSUPPORTED)?;
            let mut contents = Vec::new();
            (&mut entry).take(size + 1).read_to_end(&mut contents).map_err(|_| UNSUPPORTED)?;
            if contents.len() as u64 != size || parts.insert(name, contents).is_some() {
                return Err(UNSUPPORTED);
            }
        }
        Ok(Self(parts))
    }

    pub(super) fn saved_caret(&self) -> Result<[u32; 3], DocumentError> {
        let xml = self.xml(SETTINGS)?;
        if !xml.root_element().has_tag_name((HA, "HWPApplicationSetting")) {
            return Err(UNSUPPORTED);
        }
        let mut carets = xml.descendants().filter(|node| node.tag_name().name() == "CaretPosition");
        let caret = carets.next().ok_or(UNSUPPORTED)?;
        if caret.parent() != Some(xml.root_element()) || !caret.has_tag_name((HA, "CaretPosition"))
            || carets.next().is_some()
        {
            return Err(UNSUPPORTED);
        }
        let read = |name| caret.attribute(name).and_then(|value| value.parse::<u32>().ok()).ok_or(UNSUPPORTED);
        Ok([read("listIDRef")?, read("paraIDRef")?, read("pos")?])
    }

    pub(super) fn verify_removal(&self, after: &Self) -> Result<(), DocumentError> {
        if self.0.iter().filter(|(name, _)| name.as_str() != SECTION)
            .ne(after.0.iter().filter(|(name, _)| name.as_str() != SECTION))
        {
            return Err(UNSUPPORTED);
        }
        let before_xml = self.xml(SECTION)?;
        let after_xml = after.xml(SECTION)?;
        let (shape, rows) = host(&before_xml, true)?;
        let (empty, _) = host(&after_xml, false)?;
        let rows = rows.ok_or(UNSUPPORTED)?;
        let source = self.0.get(SECTION).ok_or(UNSUPPORTED)?;
        let saved = after.0.get(SECTION).ok_or(UNSUPPORTED)?;
        let expected = [
            &source[..shape.start], &saved[empty], &source[shape.end..rows.start], &source[rows.end..],
        ].concat();
        if expected.as_slice() != saved.as_slice() {
            return Err(UNSUPPORTED);
        }
        Ok(())
    }

    pub(super) fn table_cut_ids(&self) -> Result<Vec<u32>, DocumentError> {
        // The ordinary HWPX template places the first body caret after secPr and colPr.
        if self.saved_caret()? != [0, 0, 16] {
            return Err(UNSUPPORTED);
        }
        let section = self.xml(SECTION)?;
        let (ids, _) = table_section(&section, true)?;
        Ok(ids)
    }

    pub(super) fn verify_table_removal(&self, after: &Self) -> Result<(), DocumentError> {
        if self.0.iter().filter(|(name, _)| name.as_str() != SECTION)
            .ne(after.0.iter().filter(|(name, _)| name.as_str() != SECTION))
        {
            return Err(UNSUPPORTED);
        }
        let before_xml = self.xml(SECTION)?;
        let after_xml = after.xml(SECTION)?;
        let (before_ids, before_ranges) = table_section(&before_xml, true)?;
        let (after_ids, after_ranges) = table_section(&after_xml, false)?;
        let omit = |input: &[u8], ranges: Vec<Range<usize>>| {
            let mut output = Vec::with_capacity(input.len());
            let mut end = 0;
            for range in ranges {
                output.extend_from_slice(&input[end..range.start]);
                end = range.end;
            }
            output.extend_from_slice(&input[end..]);
            output
        };
        if before_ids != after_ids || omit(&self.0[SECTION], before_ranges) != omit(&after.0[SECTION], after_ranges) {
            return Err(UNSUPPORTED);
        }
        Ok(())
    }

    fn xml(&self, part: &str) -> Result<roxmltree::Document<'_>, DocumentError> {
        let source = self.0.get(part).ok_or(UNSUPPORTED)?;
        let text = std::str::from_utf8(source).map_err(|_| UNSUPPORTED)?;
        roxmltree::Document::parse(text).map_err(|_| UNSUPPORTED)
    }
}

fn table_section(xml: &roxmltree::Document<'_>, before: bool) -> Result<(Vec<u32>, Vec<Range<usize>>), DocumentError> {
    let root = xml.root_element();
    let paragraphs: Vec<_> = root.children().filter(|node| node.is_element()).collect();
    if !(2..=3).contains(&paragraphs.len()) || !paragraphs.iter().all(|node| node.has_tag_name((HP, "p"))) {
        return Err(UNSUPPORTED);
    }
    let id = |node: &roxmltree::Node<'_, '_>| node.attribute("id").and_then(|id| id.parse::<u32>().ok()).ok_or(UNSUPPORTED);
    let all_ids = root.descendants().filter(|node| node.has_tag_name((HP, "p"))).map(|node| id(&node))
        .collect::<Result<Vec<_>, _>>()?;
    if all_ids.iter().collect::<std::collections::HashSet<_>>().len() != all_ids.len()
        || all_ids.len() != paragraphs.len() + if before { 4 } else { 0 }
    {
        return Err(UNSUPPORTED);
    }
    let mut tables = root.descendants().filter(|node| node.has_tag_name((HP, "tbl")));
    if tables.next().is_some() != before || tables.next().is_some() {
        return Err(UNSUPPORTED);
    }
    let mut host = paragraphs[1].children().filter(|node| node.is_element());
    let run = host.next().filter(|node| node.has_tag_name((HP, "run"))).ok_or(UNSUPPORTED)?;
    if host.any(|node| !node.has_tag_name((HP, "linesegarray"))) {
        return Err(UNSUPPORTED);
    }
    let mut contents = run.children().filter(|node| node.is_element());
    let item = contents.next().ok_or(UNSUPPORTED)?;
    let valid = if before { item.has_tag_name((HP, "tbl")) } else {
        item.has_tag_name((HP, "t")) && item.attributes().len() == 0 && item.children().next().is_none()
    };
    if !valid || contents.next().is_some() { return Err(UNSUPPORTED); }
    let mut ranges = vec![item.range()];
    for paragraph in &paragraphs[1..] {
        ranges.extend(paragraph.children().filter(|node| node.has_tag_name((HP, "linesegarray"))).map(|node| node.range()));
    }
    ranges.sort_by_key(|range| range.start);
    Ok((paragraphs.iter().map(id).collect::<Result<Vec<_>, _>>()?, ranges))
}

fn host(xml: &roxmltree::Document<'_>, has_shape: bool) -> Result<(Range<usize>, Option<Range<usize>>), DocumentError> {
    let paragraphs: Vec<_> = xml.root_element().children().filter(|node| node.is_element()).collect();
    let [first, host, last] = paragraphs.as_slice() else { return Err(UNSUPPORTED) };
    if ![first, host, last].into_iter().all(|node| node.has_tag_name((HP, "p"))) {
        return Err(UNSUPPORTED);
    }
    let children: Vec<_> = host.children().filter(|node| node.is_element()).collect();
    let (run, rows) = match (has_shape, children.as_slice()) {
        (true, [run, rows]) if rows.has_tag_name((HP, "linesegarray")) => (*run, Some(rows.range())),
        (false, [run]) => (*run, None),
        _ => return Err(UNSUPPORTED),
    };
    if !run.has_tag_name((HP, "run")) {
        return Err(UNSUPPORTED);
    }
    let mut content = run.children().filter(|node| node.is_element());
    let item = content.next().ok_or(UNSUPPORTED)?;
    if content.next().is_some()
        || !item.has_tag_name((HP, if has_shape { "rect" } else { "t" }))
        || (!has_shape && (item.attributes().len() != 0 || item.children().next().is_some()))
    {
        return Err(UNSUPPORTED);
    }
    Ok((item.range(), rows))
}
