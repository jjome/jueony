use crate::{CharacterFormat, DocumentError, FileError, FontSlant, FontWeight, FormatBodyText};
use crate::{CellParagraph, CellTextRange, PageLength, Paragraph, ReplaceCellText, ReplaceText, TextPosition, TextRange, open};
use crate::temporary_references::{extract_paragraphs, with_docx_body};
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum DocxCopyError {
    InvalidSource,
    InvalidDocumentTarget,
    Import(&'static str),
    SourceChanged,
    Edit(DocumentError),
    SaveCopy(FileError),
}

pub(crate) fn file_path(path: &Path, failure: DocxCopyError) -> Result<std::path::PathBuf, DocxCopyError> {
    use std::{os::windows::ffi::OsStrExt, path::{Component, Prefix}};
    let resolved = std::path::absolute(path).map_err(|_| failure)?;
    if path.components().chain(resolved.components()).any(|component| match component {
        Component::Prefix(prefix) => matches!(prefix.kind(), Prefix::DeviceNS(_) | Prefix::Verbatim(_)),
        Component::Normal(name) => name.encode_wide().any(|unit| unit == u16::from(b':') || unit == 0),
        _ => false,
    }) {
        return Err(failure);
    }
    Ok(resolved)
}

use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{fs::OpenOptions, io::Read, os::windows::fs::{MetadataExt, OpenOptionsExt}, path::Path};

const MAX_SOURCE: usize = 16 * 1024 * 1024;
const MAX_TEXT: usize = 128 * 1024;
const MAX_PARAGRAPHS: usize = 256;
const STYLE_LOSS: &str = "DOCX styles, fonts, numbering and page layout are omitted.";
const TEXT_LOSS: &str = "Text only: DOCX styles, fonts, numbering and page layout are omitted.";
const TABLE_LOSS: &str = "Table cell paragraphs are flattened in document order; table structure is omitted.";
const OBJECT_LOSS: &str = "Images, shapes, text boxes, notes, headers, footers and embedded objects are omitted.";
const INLINE_LOSS: &str = "Links, fields and tracked changes lose their semantics; removed text and alternate content are omitted.";
const TEXT_LOSSES: &[&str] = &[
    TEXT_LOSS, TABLE_LOSS, OBJECT_LOSS, INLINE_LOSS,
];
const DIRECT_FORMAT_LOSSES: &[&str] = &[
    STYLE_LOSS, TABLE_LOSS, OBJECT_LOSS, INLINE_LOSS,
];
const TABLE_LOSSES: &[&str] = &[
    STYLE_LOSS,
    "One rectangular table keeps its rows, columns and cell text. Table styling and sizing are omitted.",
    OBJECT_LOSS, INLINE_LOSS,
];

#[derive(Clone, Copy)]
struct PlainTable {
    rows: u16,
    columns: u16,
    first_cell: usize,
}

pub struct Reviewed {
    hash: String,
    paragraphs: Vec<String>,
    table: Option<PlainTable>,
    numbered_body_paragraphs: usize,
    numbering: Option<NumberingPlan>,
    direct_formats: Vec<Vec<(std::ops::Range<usize>, DirectFormat)>>,
    /// G129: the body section's paper size and orientation, already accepted by the engine.
    /// `None` keeps the default paper.
    paper: Option<crate::SectionPageSetup>,
    /// G129: the number of DOCX sections (`w:sectPr`), the last of which gives `paper`.
    sections: usize,
}

/// G129: the notice when the source's paper size and orientation are carried over.
const PAPER_NOTICE: &str = "Section paper size and orientation are retained; margins and other page layout are omitted.";

#[derive(Default, PartialEq)]
struct DirectFormat {
    character: CharacterFormat,
    underline: bool,
    text_color: Option<[u8; 3]>,
}

enum NumberingPlan {
    Flat(u32),
    Nested(Vec<String>),
}

impl Reviewed {
    pub fn load(source: &Path) -> Result<Self, DocxCopyError> {
        let bytes = read_source(source, "docx", MAX_SOURCE)?;
        validate_package(&bytes)?;
        let (mut paragraphs, table, numbered_body_paragraphs, mut numbering, direct_formats, paper, sections) = with_docx_body(&bytes, |body, ns| {
            let paragraphs = extract_paragraphs(body, ns)?;
            let table = if paragraphs.iter().all(|text| text.chars().count() <= 256) {
                plain_table(body, ns, paragraphs.len())
            } else {
                None
            };
            let prefix = ((1..=MAX_PARAGRAPHS).contains(&paragraphs.len()) && paragraphs.iter().all(|text| !text.trim().is_empty()))
                .then(|| numbering_plan(&bytes, body, ns, paragraphs.len())).flatten();
            let direct_formats = if (1..=2).contains(&paragraphs.len()) && paragraphs.iter().all(|text| text.chars().count() <= 256) {
                let required = ["p", "p"];
                exact_children(body, ns, &required[..paragraphs.len()], &["sectPr"])
                    .and_then(|nodes| nodes.into_iter().zip(&paragraphs)
                        .map(|(node, text)| direct_format_ranges(node, ns, text)).collect())
                    .unwrap_or_default()
            } else {
                Vec::new()
            };
            Ok((paragraphs, table, numbered_body_paragraphs(body, ns), prefix, direct_formats, docx_paper(body, ns), docx_sections(body, ns)))
        })
            .map_err(|_| DocxCopyError::Import("Unsupported or malformed DOCX document."))?;
        // The engine must accept the paper with its default margins; otherwise the default paper stays.
        let paper = paper.and_then(|(paper_width, paper_height, orientation)| {
            let mut scratch = open();
            let blank = scratch.create_document().ok()?;
            let margins = scratch.section_page_setup(blank, 0).ok()?.margins;
            let setup = crate::SectionPageSetup { paper_width, paper_height, orientation, margins };
            let version = scratch.create_document_with_defaults(Some(setup), None).ok()?;
            // The save fits the table to this paper's body; the review keeps the paper only if
            // the engine accepts that table, so it never promises a paper the save cannot use.
            if let Some(table) = table {
                let at = TextPosition { paragraph: Paragraph { section: 0, index: 0 }, byte: 0 };
                scratch.insert_table_with_width(version, at, table.rows, table.columns, table_width(Some(setup))).ok()?;
            }
            Some(setup)
        });
        if let Some(NumberingPlan::Nested(labels)) = &numbering {
            let output_bytes = paragraphs.iter().map(String::len).sum::<usize>()
                + labels.iter().map(String::len).sum::<usize>();
            if output_bytes > MAX_TEXT {
                numbering = None;
            }
        }
        match &numbering {
            Some(NumberingPlan::Flat(number)) => {
                for (index, paragraph) in paragraphs.iter_mut().enumerate() {
                    paragraph.insert_str(0, &format!("{}. ", number + index as u32));
                }
            }
            Some(NumberingPlan::Nested(labels)) => {
                for (paragraph, label) in paragraphs.iter_mut().zip(labels) {
                    paragraph.insert_str(0, label);
                }
            }
            None => {}
        }
        if paragraphs.len() > MAX_PARAGRAPHS || paragraphs.iter().map(String::len).sum::<usize>() > MAX_TEXT {
            return Err(DocxCopyError::Import("DOCX exceeds the supported paragraph or text limit."));
        }
        if !paragraphs.iter().any(|text| !text.trim().is_empty()) {
            return Err(DocxCopyError::Import("The DOCX contains no supported body text."));
        }
        if paragraphs.iter().any(|text| text.chars().any(char::is_control)) {
            return Err(DocxCopyError::Import("DOCX text contains tabs, line breaks or other unsupported controls."));
        }
        Ok(Self { hash: format!("{:x}", Sha256::digest(&bytes)), paragraphs, table, numbered_body_paragraphs, numbering, direct_formats, paper, sections })
    }

    /// G129: the paper the copy is created with, when the source's is carried over.
    pub fn paper(&self) -> Option<crate::SectionPageSetup> {
        self.paper
    }

    pub fn source_hash(&self) -> &str { &self.hash }

    pub fn paragraph_count(&self) -> usize { self.paragraphs.len() }

    pub fn losses(&self) -> &'static [&'static str] {
        if self.table.is_some() {
            TABLE_LOSSES
        } else if self.direct_formats.iter().any(|ranges| !ranges.is_empty()) {
            DIRECT_FORMAT_LOSSES
        } else {
            TEXT_LOSSES
        }
    }

    /// Review notices for this source, including supported direct formatting and numbering.
    pub fn detailed_losses(&self) -> Vec<String> {
        let mut losses: Vec<_> = self.losses().iter().map(|loss| (*loss).to_owned()).collect();
        if let Some(NumberingPlan::Flat(number)) = self.numbering {
            losses.push(match self.paragraphs.len() {
                1 => format!("List label {number}. is retained as plain text; list structure is omitted."),
                2 => format!("List labels {number}. and {}. are retained as plain text; list structure is omitted.", number + 1),
                count => format!(
                    "List labels from {number}. through {}. are retained as plain text; list structure is omitted.",
                    number + count as u32 - 1,
                ),
            });
        } else if matches!(self.numbering, Some(NumberingPlan::Nested(_))) {
            losses.push("Two-level list labels are retained as plain text; list structure is omitted.".to_owned());
        } else if self.numbered_body_paragraphs > 0 {
            losses.push(format!(
                "Explicit list numbering on {} top-level body paragraph(s) will be omitted; paragraph text remains.",
                self.numbered_body_paragraphs,
            ));
        }
        if self.has_direct_bold() {
            let notice = if matches!(self.direct_formats.as_slice(), [ranges]
                if matches!(ranges.as_slice(), [(bytes, _)] if *bytes == (0..self.paragraphs[0].len()))) {
                "Explicit bold on the entire body run is retained."
            } else {
                "Explicit bold on supported body runs is retained."
            };
            losses.push(notice.to_owned());
        }
        if self.has_direct_italic() {
            losses.push("Explicit italic on supported body runs is retained.".to_owned());
        }
        if self.has_direct_underline() {
            losses.push("Explicit single underline on supported body runs is retained.".to_owned());
        }
        if self.has_direct_text_color() {
            losses.push("Explicit RGB text color on supported body runs is retained.".to_owned());
        }
        if self.paper.is_some() {
            losses.push(PAPER_NOTICE.to_owned());
            if self.sections > 1 {
                losses.push(format!(
                    "The DOCX has {} sections; only the last section's paper size and orientation are used, and section breaks are omitted.",
                    self.sections,
                ));
            }
        }
        losses
    }

    fn has_direct_bold(&self) -> bool {
        self.direct_formats.iter().flatten().any(|(_, format)| format.character.weight == Some(FontWeight::Bold))
    }

    fn has_direct_italic(&self) -> bool {
        self.direct_formats.iter().flatten().any(|(_, format)| format.character.slant == Some(FontSlant::Italic))
    }

    fn has_direct_underline(&self) -> bool {
        self.direct_formats.iter().flatten().any(|(_, format)| format.underline)
    }

    fn has_direct_text_color(&self) -> bool {
        self.direct_formats.iter().flatten().any(|(_, format)| format.text_color.is_some())
    }

    pub fn report(&self) -> Value {
        json!({
            "source_format": "docx", "format": "hwpx", "source_sha256": self.hash,
            "paragraph_count": self.paragraphs.len(), "explicitly_numbered_body_paragraphs": self.numbered_body_paragraphs,
            "preserved_decimal_prefix": match self.numbering { Some(NumberingPlan::Flat(start)) => Some(start), _ => None },
            "preserved_direct_bold": self.has_direct_bold(),
            "preserved_direct_italic": self.has_direct_italic(),
            "preserved_direct_underline": self.has_direct_underline(),
            "preserved_direct_text_color": self.has_direct_text_color(),
            "preserved_paper": self.paper.is_some(),
            "source_sections": self.sections,
            "losses": self.detailed_losses(),
        })
    }
}

// Require one uninterrupted list across the entire body.
fn numbering_plan(bytes: &[u8], body: roxmltree::Node<'_, '_>, ns: &str, count: usize) -> Option<NumberingPlan> {
    const REL_NS: &str = "http://schemas.openxmlformats.org/package/2006/relationships";
    const WORD_NS: &str = "http://schemas.openxmlformats.org/wordprocessingml/2006/main";
    if ns != WORD_NS { return None; }
    let blocks: Vec<_> = body.children().filter(|node| node.is_element() && !node.has_tag_name((ns, "sectPr"))).collect();
    if blocks.len() != count { return None; }
    let item = |paragraph| {
        if !is_plain_paragraph(paragraph, ns) { return None; }
        let properties = exact_children(paragraph, ns, &["pPr"], &["r"])?[0];
        let numbering = exact_children(properties, ns, &["numPr"], &[])?[0];
        let fields = exact_children(numbering, ns, &["ilvl", "numId"], &[])?;
        let level = match fields[0].attribute((ns, "val"))? {
            "0" => 0,
            "1" => 1,
            _ => return None,
        };
        let id = fields[1].attribute((ns, "val"))?.parse::<u32>().ok().filter(|id| *id != 0)?;
        Some((id, level))
    };
    let (instance_id, _) = item(*blocks.first()?)?;
    let levels: Vec<_> = blocks.into_iter().map(|paragraph| {
        let (id, level) = item(paragraph)?;
        (id == instance_id).then_some(level)
    }).collect::<Option<_>>()?;

    let mut archive = zip::ZipArchive::new(std::io::Cursor::new(bytes)).ok()?;
    let mut read = |path: &str| {
        // Bound the additional XML inspection.
        let mut xml = String::new();
        archive.by_name(path).ok()?.take(64 * 1024 + 1).read_to_string(&mut xml).ok()?;
        (xml.len() <= 64 * 1024).then_some(xml)
    };
    const TYPES_NS: &str = "http://schemas.openxmlformats.org/package/2006/content-types";
    let types = read("[Content_Types].xml")?;
    let types_doc = roxmltree::Document::parse(&types).ok()?;
    if !types_doc.root_element().has_tag_name((TYPES_NS, "Types")) { return None; }
    let mut overrides = types_doc.root_element().children().filter(|node| {
        node.has_tag_name((TYPES_NS, "Override")) && node.attribute("PartName") == Some("/word/numbering.xml")
    });
    if overrides.next()?.attribute("ContentType")
        != Some("application/vnd.openxmlformats-officedocument.wordprocessingml.numbering+xml")
        || overrides.next().is_some()
    { return None; }
    let relations = read("word/_rels/document.xml.rels")?;
    let rel_doc = roxmltree::Document::parse(&relations).ok()?;
    let root = rel_doc.root_element();
    if !root.has_tag_name((REL_NS, "Relationships")) { return None; }
    let relation = exact_children(root, REL_NS, &["Relationship"], &[])?[0];
    if relation.attribute("Type") != Some("http://schemas.openxmlformats.org/officeDocument/2006/relationships/numbering")
        || relation.attribute("Target") != Some("numbering.xml") || relation.attribute("TargetMode").is_some()
    { return None; }
    let xml = read("word/numbering.xml")?;
    let number_doc = roxmltree::Document::parse(&xml).ok()?;
    let root = number_doc.root_element();
    if !root.has_tag_name((ns, "numbering")) { return None; }
    let definitions = exact_children(root, ns, &["abstractNum", "num"], &[])?;
    let abstract_id = definitions[0].attribute((ns, "abstractNumId"))?.parse::<u32>().ok()?;
    if definitions[1].attribute((ns, "numId"))?.parse::<u32>().ok()? != instance_id
        || exact_children(definitions[1], ns, &["abstractNumId"], &["lvlOverride"])?[0]
            .attribute((ns, "val"))?.parse::<u32>().ok()? != abstract_id
    { return None; }
    let kind = definitions[0].children().find(roxmltree::Node::is_element)?.attribute((ns, "val"))?;
    if kind == "multilevel" {
        exact_children(definitions[1], ns, &["abstractNumId"], &[])?;
        let fields = exact_children(definitions[0], ns, &["multiLevelType", "lvl", "lvl"], &[])?;
        let parent = decimal_level(fields[1], ns, "0", "%1.")?;
        let child = decimal_level(fields[2], ns, "1", "%1.%2.")?;
        return nested_labels(&levels, parent, child).map(NumberingPlan::Nested);
    }
    let definition = exact_children(definitions[0], ns, &["multiLevelType", "lvl"], &[])?;
    if kind != "singleLevel" || levels.iter().any(|&level| level != 0) { return None; }
    let base = decimal_level(definition[1], ns, "0", "%1.")?;
    let mut overrides = definitions[1].children().filter(|node| node.has_tag_name((ns, "lvlOverride")));
    let start = match overrides.next() {
        None => base,
        Some(node) => {
            if overrides.next().is_some() || node.attribute((ns, "ilvl")) != Some("0") {
                return None;
            }
            exact_children(node, ns, &["startOverride"], &[])?[0]
                .attribute((ns, "val"))?.parse::<u32>().ok()?
        }
    };
    let last = start.checked_add((count - 1) as u32)?;
    (start > 0 && last <= i32::MAX as u32).then_some(NumberingPlan::Flat(start))
}

fn decimal_level(node: roxmltree::Node<'_, '_>, ns: &str, depth: &str, pattern: &str) -> Option<u32> {
    let level = exact_children(node, ns, &["start", "numFmt", "suff", "lvlText"], &[])?;
    if node.attribute((ns, "ilvl")) != Some(depth) || level[1].attribute((ns, "val")) != Some("decimal")
        || level[2].attribute((ns, "val")) != Some("space") || level[3].attribute((ns, "val")) != Some(pattern)
    {
        return None;
    }
    level[0].attribute((ns, "val"))?.parse::<u32>().ok()
        .filter(|number| (1..=i32::MAX as u32).contains(number))
}

fn nested_labels(levels: &[u8], parent_start: u32, child_start: u32) -> Option<Vec<String>> {
    if levels.first() != Some(&0) || !levels.contains(&1) { return None; }
    let mut parent = parent_start - 1;
    let mut child = child_start - 1;
    levels.iter().map(|&level| {
        if level == 0 {
            parent += 1;
            child = child_start - 1;
            (parent <= i32::MAX as u32).then(|| format!("{parent}. "))
        } else {
            child += 1;
            (child <= i32::MAX as u32).then(|| format!("{parent}.{child}. "))
        }
    }).collect()
}

fn direct_format_ranges(paragraph: roxmltree::Node<'_, '_>, ns: &str, text: &str) -> Option<Vec<(std::ops::Range<usize>, DirectFormat)>> {
    let mut rest = text;
    let mut ranges = Vec::new();
    for run in paragraph.children().filter(roxmltree::Node::is_element) {
        if !run.has_tag_name((ns, "r")) { return None; }
        let (node, format) = if let Some(fields) = exact_children(run, ns, &["t"], &[]) {
            (fields[0], DirectFormat::default())
        } else {
            let fields = exact_children(run, ns, &["rPr", "t"], &[])?;
            let mut format = DirectFormat::default();
            for style in fields[0].children().filter(roxmltree::Node::is_element) {
                if style.tag_name().namespace() != Some(ns)
                    || style.children().any(|node| node.is_element())
                    || !style.attributes().all(|attribute| attribute.namespace() == Some(ns) && attribute.name() == "val")
                {
                    return None;
                }
                match (style.tag_name().name(), style.attribute((ns, "val"))) {
                    ("b", None | Some("1" | "true")) if format.character.weight.is_none() => {
                        format.character.weight = Some(FontWeight::Bold);
                    }
                    ("i", None | Some("1" | "true")) if format.character.slant.is_none() => {
                        format.character.slant = Some(FontSlant::Italic);
                    }
                    ("u", Some("single")) if !format.underline => {
                        format.underline = true;
                    }
                    ("color", Some(value)) if format.text_color.is_none()
                        && value.len() == 6 && value.bytes().all(|byte| byte.is_ascii_hexdigit()) =>
                    {
                        let [_, red, green, blue] = u32::from_str_radix(value, 16).ok()?.to_be_bytes();
                        format.text_color = Some([red, green, blue]);
                    }
                    _ => return None,
                }
            }
            if format == DirectFormat::default() { return None; }
            (fields[1], format)
        };
        if node.children().any(|node| node.is_element()) { return None; }
        let start = text.len() - rest.len();
        for fragment in node.children().filter_map(|child| child.is_text().then(|| child.text()).flatten()) {
            rest = rest.strip_prefix(fragment)?;
        }
        let end = text.len() - rest.len();
        if format != DirectFormat::default() && start != end { ranges.push((start..end, format)); }
    }
    rest.is_empty().then_some(ranges)
}

/// G129: the number of sections: one `w:sectPr` in a paragraph's properties ends each earlier
/// section, and the body's final `w:sectPr` the last one.
fn docx_sections(body: roxmltree::Node<'_, '_>, ns: &str) -> usize {
    let breaks = body.descendants()
        .filter(|node| node.has_tag_name((ns, "sectPr")) && node.parent().is_some_and(|parent| parent.has_tag_name((ns, "pPr"))))
        .count();
    breaks + 1
}

/// The width of the copied table: the usual 32,000 HWPUNIT, narrowed to fit the body width (page
/// width less the left, right and gutter margins) of a carried paper that is narrower.
fn table_width(paper: Option<crate::SectionPageSetup>) -> PageLength {
    const USUAL: u32 = 32_000;
    // The engine refuses a new table wider than the body area less its outer margins (2 × 283
    // HWPUNIT, rhwp-wrap `table_creation::distribute_width`). A little more absorbs the rounding
    // of the body area it measures.
    const OUTER: u32 = 2 * 283 + 34;
    let Some(setup) = paper else { return PageLength(USUAL) };
    let page = match setup.orientation {
        crate::PageOrientation::Portrait => setup.paper_width.0,
        crate::PageOrientation::Landscape => setup.paper_height.0,
    };
    let margins = setup.margins;
    let body = page.saturating_sub(margins.left.0).saturating_sub(margins.right.0).saturating_sub(margins.gutter.0);
    PageLength(USUAL.min(body.saturating_sub(OUTER)))
}

/// G129: the paper of the body's final section (`w:sectPr/w:pgSz`) in 1/7200 inch (twips × 5),
/// as stock width and height before orientation. A page wider than tall is landscape. Missing,
/// zero or implausible sizes keep the default paper.
fn docx_paper(body: roxmltree::Node<'_, '_>, ns: &str) -> Option<(PageLength, PageLength, crate::PageOrientation)> {
    let section = body.children().filter(roxmltree::Node::is_element).last()
        .filter(|node| node.has_tag_name((ns, "sectPr")))?;
    let size = section.children().find(|node| node.has_tag_name((ns, "pgSz")))?;
    // Up to 22 inches on a side.
    let twips = |name: &str| size.attribute((ns, name))?.parse::<u32>().ok().filter(|value| (720..=31_680).contains(value));
    let (width, height) = (twips("w")?, twips("h")?);
    Some(if width > height {
        (PageLength(height * 5), PageLength(width * 5), crate::PageOrientation::Landscape)
    } else {
        (PageLength(width * 5), PageLength(height * 5), crate::PageOrientation::Portrait)
    })
}

fn exact_children<'a, 'input>(
    node: roxmltree::Node<'a, 'input>, ns: &str, required: &[&str], trailing: &[&str],
) -> Option<Vec<roxmltree::Node<'a, 'input>>> {
    let mut elements = node.children().filter(roxmltree::Node::is_element);
    let mut result = Vec::new();
    for &name in required {
        let child = elements.next().filter(|child| child.has_tag_name((ns, name)))?;
        result.push(child);
    }
    elements.all(|child| child.tag_name().namespace() == Some(ns) && trailing.contains(&child.tag_name().name()))
        .then_some(result)
}

fn numbered_body_paragraphs(body: roxmltree::Node<'_, '_>, ns: &str) -> usize {
    fn child<'a, 'input>(node: roxmltree::Node<'a, 'input>, ns: &str, name: &str) -> Option<roxmltree::Node<'a, 'input>> {
        node.children().find(|node| node.has_tag_name((ns, name)))
    }
    body.children().filter(|paragraph| {
        paragraph.has_tag_name((ns, "p")) && child(*paragraph, ns, "pPr")
            .and_then(|properties| child(properties, ns, "numPr"))
            .and_then(|numbering| child(numbering, ns, "numId"))
            .and_then(|id| id.attribute((ns, "val")))
            .and_then(|id| id.parse::<u32>().ok())
            .is_some_and(|id| id != 0)
    }).count()
}

// Preserve a small, unmerged table with at most one plain paragraph on each side.
fn plain_table(body: roxmltree::Node<'_, '_>, ns: &str, paragraphs: usize) -> Option<PlainTable> {
    let mut blocks = body.children().filter(|node| node.is_element() && !node.has_tag_name((ns, "sectPr")));
    let first = blocks.next()?;
    let (table, first_cell) = if is_plain_paragraph(first, ns) {
        (blocks.next()?, 1)
    } else {
        (first, 0)
    };
    let body_paragraphs = first_cell + match blocks.next() {
        Some(after) if is_plain_paragraph(after, ns) => 1,
        Some(_) => return None,
        None => 0,
    };
    if blocks.next().is_some() || !table.has_tag_name((ns, "tbl"))
        || !has_only(table, ns, &["tblPr", "tblGrid", "tr"])
    {
        return None;
    }
    let rows: Vec<_> = table.children().filter(|node| node.has_tag_name((ns, "tr"))).collect();
    let row_count = u16::try_from(rows.len()).ok().filter(|count| (1..=8).contains(count))?;
    let mut columns = None;
    for row in rows {
        if !has_only(row, ns, &["tc"]) { return None; }
        let mut width = 0;
        for cell in row.children().filter(roxmltree::Node::is_element) {
            if !has_only(cell, ns, &["tcPr", "p"]) { return None; }
            let mut content = cell.children().filter(roxmltree::Node::is_element);
            let first = content.next()?;
            let paragraph = if first.has_tag_name((ns, "tcPr")) {
                if !has_only(first, ns, &["tcW", "tcBorders", "shd", "tcMar", "vAlign", "noWrap"]) { return None; }
                content.next()?
            } else {
                first
            };
            if content.next().is_some() || !is_plain_paragraph(paragraph, ns) {
                return None;
            }
            width += 1;
        }
        if !(1..=4).contains(&width) || columns.is_some_and(|expected| width != expected) {
            return None;
        }
        columns = Some(width);
    }
    let columns = columns?;
    if let Some(grid) = table.children().find(|node| node.has_tag_name((ns, "tblGrid"))) {
        if !has_only(grid, ns, &["gridCol"])
            || grid.children().filter(roxmltree::Node::is_element).count() != usize::from(columns)
        {
            return None;
        }
    }
    if usize::from(row_count * columns) + body_paragraphs != paragraphs { return None; }
    Some(PlainTable { rows: row_count, columns, first_cell })
}

fn is_plain_paragraph(node: roxmltree::Node<'_, '_>, ns: &str) -> bool {
    node.has_tag_name((ns, "p")) && has_only(node, ns, &["pPr", "r"])
        && node.children().filter(|child| child.has_tag_name((ns, "r")))
            .all(|run| has_only(run, ns, &["rPr", "t"]))
}

fn has_only(node: roxmltree::Node<'_, '_>, ns: &str, names: &[&str]) -> bool {
    node.children().filter(roxmltree::Node::is_element)
        .all(|child| child.tag_name().namespace() == Some(ns) && names.contains(&child.tag_name().name()))
}

pub fn read_source(source: &Path, format: &str, limit: usize) -> Result<Vec<u8>, DocxCopyError> {
    let source = file_path(source, DocxCopyError::InvalidSource)?;
    if !extension(&source, format) {
        return Err(DocxCopyError::Import("The source extension does not match the import format."));
    }
    let file = OpenOptions::new().read(true).share_mode(1).custom_flags(0x0020_0000)
        .open(source).map_err(|_| DocxCopyError::Import("Cannot open the import source."))?;
    let metadata = file.metadata().map_err(|_| DocxCopyError::Import("Cannot inspect the import source."))?;
    if !metadata.is_file() || metadata.file_attributes() & 0x400 != 0 {
        return Err(DocxCopyError::Import("Use an ordinary file for the import source."));
    }
    let mut bytes = Vec::new();
    file.take(limit as u64 + 1).read_to_end(&mut bytes)
        .map_err(|_| DocxCopyError::Import("Cannot read the import source."))?;
    if bytes.len() > limit {
        return Err(DocxCopyError::Import("The source exceeds the import byte limit."));
    }
    Ok(bytes)
}

fn validate_package(bytes: &[u8]) -> Result<(), DocxCopyError> {
    const TYPES_NS: &str = "http://schemas.openxmlformats.org/package/2006/content-types";
    const DOCX_MAIN: &str = "application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml";
    const INVALID: DocxCopyError = DocxCopyError::Import("The ZIP is not a supported non-macro DOCX package.");
    let mut archive = zip::ZipArchive::new(std::io::Cursor::new(bytes)).map_err(|_| INVALID)?;
    if archive.file_names().any(|name| name.to_ascii_lowercase().ends_with("/vbaproject.bin")) {
        return Err(INVALID);
    }
    let mut xml = String::new();
    archive.by_name("[Content_Types].xml").map_err(|_| INVALID)?
        .take(64 * 1024 + 1).read_to_string(&mut xml).map_err(|_| INVALID)?;
    if xml.len() > 64 * 1024 {
        return Err(INVALID);
    }
    let doc = roxmltree::Document::parse(&xml).map_err(|_| INVALID)?;
    let root = doc.root_element();
    if !root.has_tag_name((TYPES_NS, "Types")) {
        return Err(INVALID);
    }
    let mut main = root.children().filter(|node| {
        node.has_tag_name((TYPES_NS, "Override")) && node.attribute("PartName") == Some("/word/document.xml")
    });
    if main.next().and_then(|node| node.attribute("ContentType")) != Some(DOCX_MAIN) || main.next().is_some() {
        return Err(INVALID);
    }
    Ok(())
}

pub fn extension(path: &Path, expected: &str) -> bool {
    path.extension().is_some_and(|value| value.eq_ignore_ascii_case(expected))
}

pub fn review(source: &Path) -> Result<Value, DocxCopyError> {
    Ok(Reviewed::load(source)?.report())
}

pub fn save(source: &Path, target: &Path, approved: &str) -> Result<Value, DocxCopyError> {
    let target = file_path(target, DocxCopyError::InvalidDocumentTarget)?;
    if !extension(&target, "hwpx") {
        return Err(DocxCopyError::Import("The new target must have the .hwpx extension."));
    }
    let reviewed = Reviewed::load(source)?;
    if !reviewed.hash.eq_ignore_ascii_case(approved) {
        return Err(DocxCopyError::SourceChanged);
    }
    let mut editor = open();
    let mut version = match reviewed.paper {
        Some(paper) => editor.create_document_with_defaults(Some(paper), None),
        None => editor.create_document(),
    }.map_err(DocxCopyError::Edit)?;
    let mut position = TextPosition { paragraph: Paragraph { section: 0, index: 0 }, byte: 0 };
    if let Some(table) = reviewed.table {
        let end_cell = table.first_cell + usize::from(table.rows * table.columns);
        if table.first_cell != 0 {
            let before = &reviewed.paragraphs[0];
            version = editor.replace_text(ReplaceText {
                version, range: TextRange { paragraph: position.paragraph, bytes: 0..0 }, replacement: before,
            }).map_err(DocxCopyError::Edit)?;
            position.byte = before.len();
            // Leave a blank anchor between the body paragraphs for the table to replace.
            let anchor = editor.split_paragraph(version, position).map_err(DocxCopyError::Edit)?;
            position = anchor.caret;
            version = anchor.version;
        }
        let created = editor.insert_table_with_width(version, position, table.rows, table.columns, table_width(reviewed.paper))
            .map_err(DocxCopyError::Edit)?;
        version = created.version;
        if let Some(after_text) = reviewed.paragraphs.get(end_cell) {
            // Table creation supplies the empty paragraph immediately after its host.
            let after = Paragraph { index: created.table.anchor.index + 1, ..created.table.anchor };
            version = editor.replace_text(ReplaceText {
                version, range: TextRange { paragraph: after, bytes: 0..0 },
                replacement: after_text,
            }).map_err(DocxCopyError::Edit)?;
        }
        for (index, text) in reviewed.paragraphs[table.first_cell..end_cell].iter().enumerate().filter(|(_, text)| !text.is_empty()) {
            let index = index as u16;
            let paragraph = CellParagraph {
                table: created.table, row: index / table.columns, column: index % table.columns, paragraph: 0,
            };
            version = editor.replace_cell_text(ReplaceCellText {
                version, range: CellTextRange { paragraph, bytes: 0..0 }, replacement: text,
            }).map_err(DocxCopyError::Edit)?.version;
        }
        editor.save_new_file(version, target).map_err(DocxCopyError::SaveCopy)?;
        return Ok(reviewed.report());
    }
    for (index, text) in reviewed.paragraphs.iter().enumerate() {
        if index != 0 {
            let split = editor.split_paragraph(version, position).map_err(DocxCopyError::Edit)?;
            version = split.version;
            position = split.caret;
        }
        version = editor.replace_text(ReplaceText {
            version, range: TextRange { paragraph: position.paragraph, bytes: 0..0 }, replacement: text,
        }).map_err(DocxCopyError::Edit)?;
        position.byte = text.len();
    }
    for (index, ranges) in reviewed.direct_formats.iter().enumerate().filter(|(_, ranges)| !ranges.is_empty()) {
        let paragraph = Paragraph { section: 0, index };
        let stored = editor.paragraph(version, paragraph).map_err(DocxCopyError::Edit)?;
        if stored != reviewed.paragraphs[index] {
            return Err(DocxCopyError::Import("The saved body differs from the approved formatting ranges."));
        }
        for (bytes, format) in ranges {
            let range = TextRange { paragraph, bytes: bytes.clone() };
            if format.character != CharacterFormat::default() {
                version = editor.set_body_character_format(FormatBodyText {
                    version,
                    range: range.clone(),
                    format: format.character,
                }).map_err(DocxCopyError::Edit)?;
            }
            if let Some(rgb) = format.text_color {
                version = editor.set_body_text_color(version, range.clone(), rgb).map_err(DocxCopyError::Edit)?;
            }
            if format.underline {
                version = editor.set_body_underline(version, range, true).map_err(DocxCopyError::Edit)?;
            }
        }
    }
    editor.save_new_file(version, target).map_err(DocxCopyError::SaveCopy)?;
    Ok(reviewed.report())
}

#[cfg(test)]
#[test]
fn reports_only_explicit_nonzero_top_level_list_ids() {
    let xml = roxmltree::Document::parse(r#"
        <w:body xmlns:w="urn:word">
          <w:p><w:pPr><w:numPr><w:numId w:val="1"/></w:numPr></w:pPr></w:p>
          <w:p><w:pPr><w:numPr><w:numId w:val="0"/></w:numPr></w:pPr></w:p>
          <w:p><w:pPr><w:pStyle w:val="Numbered"/></w:pPr></w:p>
          <w:tbl><w:tr><w:tc><w:p><w:pPr><w:numPr><w:numId w:val="2"/></w:numPr></w:pPr></w:p></w:tc></w:tr></w:tbl>
        </w:body>"#).unwrap();
    assert_eq!(numbered_body_paragraphs(xml.root_element(), "urn:word"), 1);
    let mut review = Reviewed {
        hash: String::new(), paragraphs: vec![String::new()], table: None, numbered_body_paragraphs: 1, numbering: None, direct_formats: Vec::new(),
        paper: None, sections: 1,
    };
    assert_eq!(review.report()["explicitly_numbered_body_paragraphs"], 1);
    let generic: &'static [&'static str] = review.losses();
    assert_eq!(generic, TEXT_LOSSES);
    assert!(review.detailed_losses().iter().any(|loss| loss.contains("on 1 top-level")));
    review.numbered_body_paragraphs = 0;
    assert_eq!(review.detailed_losses(), TEXT_LOSSES);
}
