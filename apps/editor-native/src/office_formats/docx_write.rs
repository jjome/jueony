//! A [`Flow`] written as a Word document (DOCX, ECMA-376 transitional).
use std::fmt::Write as _;

use super::flow::*;
use super::images;
use super::package::PackageWriter;

const DECLARATION: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>"#;
const NAMES: &str = concat!(
    r#"xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships""#,
    r#" xmlns:wp="http://schemas.openxmlformats.org/drawingml/2006/wordprocessingDrawing" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main""#,
    r#" xmlns:pic="http://schemas.openxmlformats.org/drawingml/2006/picture""#,
);
const RELATION: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";

/// One part of the package with the pictures, links and parts it names.
#[derive(Default)]
struct Relations {
    items: Vec<(String, String, bool)>,
}

impl Relations {
    fn add(&mut self, kind: &str, target: &str, outside: bool) -> String {
        let index = self.items.iter().position(|(known, path, _)| known == kind && path == target).unwrap_or_else(|| {
            self.items.push((kind.to_owned(), target.to_owned(), outside));
            self.items.len() - 1
        });
        format!("rId{}", index + 1)
    }

    fn xml(&self) -> String {
        let mut out = format!(r#"{DECLARATION}<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">"#);
        for (index, (kind, target, outside)) in self.items.iter().enumerate() {
            let _ = write!(out, r#"<Relationship Id="rId{}" Type="{RELATION}/{kind}" Target="{}"{}/>"#,
                index + 1, escape(target), if *outside { r#" TargetMode="External""# } else { "" });
        }
        out.push_str("</Relationships>");
        out
    }
}

struct Writer<'a> {
    flow: &'a Flow,
    relations: Relations,
    /// What the notes name, in a part of their own each: footnotes, endnotes, comments.
    note_relations: [Relations; 3],
    /// Pictures written so far: image, path in the package, bytes.
    media: Vec<(usize, String, Vec<u8>)>,
    notes: [Vec<String>; 2],
    comments: Vec<String>,
    /// The numbers of the memos begun so far, and whether Word takes one here: not in a header,
    /// footer or note.
    memos: Vec<u32>,
    no_memos: bool,
    next: u32,
    bookmarks: u32,
    styles: Vec<(String, ParagraphLook, TextLook, Option<u8>)>,
    base: TextLook,
    in_note: bool,
}

/// Twentieths of a point.
fn twips(length: i32) -> i32 {
    (f64::from(length) / 5.0).round() as i32
}

fn emu(length: i32) -> i64 {
    i64::from(length) * 127
}

pub fn write(flow: &Flow) -> Option<Vec<u8>> {
    let base = flow.sections.iter().flat_map(|section| &section.blocks).find_map(|block| match block {
        Block::Paragraph(paragraph) if paragraph.outline.is_none() && !paragraph.is_empty() => Some(paragraph.look.clone()),
        _ => None,
    }).unwrap_or_default();
    let base = TextLook { font: base.font, latin_font: base.latin_font, size: base.size, ..TextLook::default() };
    let mut writer = Writer {
        flow, relations: Relations::default(), note_relations: Default::default(), media: Vec::new(), notes: [Vec::new(), Vec::new()],
        comments: Vec::new(), memos: Vec::new(), no_memos: false, next: 1, bookmarks: 0, styles: Vec::new(), base, in_note: false,
    };
    const PARTS: [&str; 6] = ["styles", "settings", "numbering", "footnotes", "endnotes", "comments"];
    for part in PARTS {
        writer.relations.add(part, &format!("{part}.xml"), false);
    }
    let mut body = String::new();
    let mut parts: Vec<(String, String, Relations)> = Vec::new();
    let mut even_and_odd = false;
    let empty = FlowSection { blocks: vec![Block::Paragraph(FlowParagraph::default())], ..FlowSection::default() };
    let sections: Vec<&FlowSection> = if flow.sections.is_empty() { vec![&empty] } else { flow.sections.iter().collect() };
    for (index, section) in sections.iter().enumerate() {
        let mut setup = String::new();
        for (tag, list) in [("header", &section.headers), ("footer", &section.footers)] {
            let split = list.iter().any(|(kind, _)| *kind != PageKind::Both);
            even_and_odd |= split;
            for (kind, blocks) in list {
                let outside = std::mem::take(&mut writer.relations);
                writer.no_memos = true;
                let inside = writer.blocks(blocks, true);
                writer.no_memos = false;
                let relations = std::mem::replace(&mut writer.relations, outside);
                let path = format!("{tag}{}.xml", parts.len() + 1);
                let root = if tag == "header" { "hdr" } else { "ftr" };
                parts.push((path.clone(), format!("{DECLARATION}<w:{root} {NAMES}>{inside}</w:{root}>"), relations));
                let id = writer.relations.add(tag, &path, false);
                let kinds: &[&str] = match kind {
                    PageKind::Even => &["even"],
                    PageKind::Both if split => &["default", "even"],
                    _ => &["default"],
                };
                for kind in kinds {
                    if !setup.contains(&format!("<w:{tag}Reference w:type=\"{kind}\"")) {
                        let _ = write!(setup, r#"<w:{tag}Reference w:type="{kind}" r:id="{id}"/>"#);
                    }
                }
            }
        }
        let page = &section.page;
        if index > 0 {
            setup.push_str(r#"<w:type w:val="nextPage"/>"#);
        }
        let _ = write!(setup,
            r#"<w:pgSz w:w="{}" w:h="{}"{}/><w:pgMar w:top="{}" w:right="{}" w:bottom="{}" w:left="{}" w:header="{}" w:footer="{}" w:gutter="0"/>"#,
            twips(page.width), twips(page.height), if page.landscape() { r#" w:orient="landscape""# } else { "" },
            twips(page.top), twips(page.right), twips(page.bottom), twips(page.left), twips(page.header), twips(page.footer),
        );
        if let Some(number) = section.first_page_number {
            let _ = write!(setup, r#"<w:pgNumType w:start="{number}"/>"#);
        }
        let _ = write!(setup, r#"<w:cols w:num="{}" w:space="{}"/>"#, page.columns.max(1), twips(page.column_gap));
        let setup = format!("<w:sectPr>{setup}</w:sectPr>");
        body.push_str(&writer.blocks(&section.blocks, false));
        if index + 1 < sections.len() {
            let _ = write!(body, r#"<w:p><w:pPr><w:spacing w:before="0" w:after="0" w:line="20" w:lineRule="exact"/>{setup}</w:pPr></w:p>"#);
        } else {
            body.push_str(&setup);
        }
    }

    let mut package = PackageWriter::new(None);
    let mut types = String::from(concat!(
        r#"<Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/>"#,
        r#"<Default Extension="png" ContentType="image/png"/><Default Extension="jpg" ContentType="image/jpeg"/><Default Extension="gif" ContentType="image/gif"/>"#,
        r#"<Override PartName="/word/document.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml"/>"#,
        r#"<Override PartName="/docProps/core.xml" ContentType="application/vnd.openxmlformats-package.core-properties+xml"/>"#,
    ));
    for part in PARTS {
        let _ = write!(types, r#"<Override PartName="/word/{part}.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.{part}+xml"/>"#);
    }
    for (path, ..) in &parts {
        let kind = if path.starts_with("header") { "header" } else { "footer" };
        let _ = write!(types, r#"<Override PartName="/word/{path}" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.{kind}+xml"/>"#);
    }
    package.add("[Content_Types].xml", format!(r#"{DECLARATION}<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types">{types}</Types>"#).as_bytes());
    for (path, xml, relations) in &parts {
        package.add(&format!("word/{path}"), xml.as_bytes());
        package.add(&format!("word/_rels/{path}.rels"), relations.xml().as_bytes());
    }
    package.add("_rels/.rels", format!(
        r#"{DECLARATION}<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="{RELATION}/officeDocument" Target="word/document.xml"/><Relationship Id="rId2" Type="http://schemas.openxmlformats.org/package/2006/relationships/metadata/core-properties" Target="docProps/core.xml"/></Relationships>"#
    ).as_bytes());
    package.add("docProps/core.xml", format!(
        r#"{DECLARATION}<cp:coreProperties xmlns:cp="http://schemas.openxmlformats.org/package/2006/metadata/core-properties" xmlns:dc="http://purl.org/dc/elements/1.1/"><dc:title>{}</dc:title></cp:coreProperties>"#,
        escape(&flow.title),
    ).as_bytes());
    package.add("word/document.xml", format!("{DECLARATION}<w:document {NAMES}><w:body>{body}</w:body></w:document>").as_bytes());
    package.add("word/_rels/document.xml.rels", writer.relations.xml().as_bytes());
    for (index, item) in ["footnote", "endnote"].into_iter().enumerate() {
        let mut out = format!(
            r#"{DECLARATION}<w:{item}s {NAMES}><w:{item} w:type="separator" w:id="-1"><w:p><w:r><w:separator/></w:r></w:p></w:{item}><w:{item} w:type="continuationSeparator" w:id="0"><w:p><w:r><w:continuationSeparator/></w:r></w:p></w:{item}>"#
        );
        for (index, note) in writer.notes[index].iter().enumerate() {
            let _ = write!(out, r#"<w:{item} w:id="{}">{note}</w:{item}>"#, index + 1);
        }
        let _ = write!(out, "</w:{item}s>");
        package.add(&format!("word/{item}s.xml"), out.as_bytes());
        package.add(&format!("word/_rels/{item}s.xml.rels"), writer.note_relations[index].xml().as_bytes());
    }
    package.add("word/comments.xml", format!("{DECLARATION}<w:comments {NAMES}>{}</w:comments>", writer.comments.concat()).as_bytes());
    package.add("word/_rels/comments.xml.rels", writer.note_relations[2].xml().as_bytes());
    package.add("word/numbering.xml", writer.numbering().as_bytes());
    package.add("word/styles.xml", writer.style_sheet().as_bytes());
    package.add("word/settings.xml", format!(
        r#"{DECLARATION}<w:settings {NAMES}><w:defaultTabStop w:val="800"/>{}<w:footnotePr><w:footnote w:id="-1"/><w:footnote w:id="0"/></w:footnotePr><w:endnotePr><w:endnote w:id="-1"/><w:endnote w:id="0"/></w:endnotePr><w:compat><w:compatSetting w:name="compatibilityMode" w:uri="http://schemas.microsoft.com/office/word" w:val="15"/></w:compat><w:themeFontLang w:val="en-US" w:eastAsia="ko-KR"/></w:settings>"#,
        if even_and_odd { "<w:evenAndOddHeaders/>" } else { "" },
    ).as_bytes());
    for (_, path, data) in &writer.media {
        package.add_picture(&format!("word/{path}"), data);
    }
    package.finish()
}

fn on(out: &mut String, shown: bool, tag: &str) {
    if shown {
        let _ = write!(out, "<w:{tag}/>");
    }
}

fn letter_properties(look: &TextLook) -> String {
    let mut out = String::new();
    let (latin, hangul) = (escape(&look.latin_font), escape(&look.font));
    let _ = write!(out, r#"<w:rFonts w:ascii="{latin}" w:eastAsia="{hangul}" w:hAnsi="{latin}" w:cs="{latin}"/>"#);
    on(&mut out, look.bold, "b");
    on(&mut out, look.italic, "i");
    on(&mut out, look.strike, "strike");
    on(&mut out, look.outline, "outline");
    on(&mut out, look.shadow, "shadow");
    on(&mut out, look.emboss, "emboss");
    on(&mut out, look.engrave, "imprint");
    let _ = write!(out, r#"<w:color w:val="{}"/>"#, hex_color(look.color));
    if look.spacing != 0 {
        let _ = write!(out, r#"<w:spacing w:val="{}"/>"#, twips(look.size * look.spacing / 100));
    }
    if look.ratio != 100 {
        let _ = write!(out, r#"<w:w w:val="{}"/>"#, look.ratio);
    }
    if look.offset != 0 {
        // Half points, up for Word and down for Hangul.
        let _ = write!(out, r#"<w:position w:val="{}"/>"#, -look.size * look.offset / 100 / 50);
    }
    let half = (f64::from(look.size) / 50.0).round().max(2.0) as i32;
    let _ = write!(out, r#"<w:sz w:val="{half}"/><w:szCs w:val="{half}"/>"#);
    let line = match look.underline {
        Underline::None => "",
        Underline::Single => "single",
        Underline::Double => "double",
        Underline::Dotted => "dotted",
        Underline::Dashed => "dash",
        Underline::Wave => "wave",
    };
    if !line.is_empty() {
        let color = look.underline_color.map_or_else(|| "auto".to_owned(), hex_color);
        let _ = write!(out, r#"<w:u w:val="{line}" w:color="{color}"/>"#);
    }
    if let Some(shade) = look.shade {
        let _ = write!(out, r#"<w:shd w:val="clear" w:color="auto" w:fill="{}"/>"#, hex_color(shade));
    }
    if look.superscript || look.subscript {
        let _ = write!(out, r#"<w:vertAlign w:val="{}"/>"#, if look.superscript { "superscript" } else { "subscript" });
    }
    out
}

fn border(out: &mut String, name: &str, edge: &Edge, space: i32) {
    let kind = match edge.kind {
        EdgeKind::None => {
            let _ = write!(out, r#"<w:{name} w:val="nil"/>"#);
            return;
        }
        EdgeKind::Solid => "single",
        EdgeKind::Dash => "dashed",
        EdgeKind::Dot => "dotted",
        EdgeKind::Double => "double",
    };
    let eighths = (f64::from(edge.width) / 100.0 * 72.0 / 25.4 * 8.0).round().clamp(2.0, 96.0) as i32;
    let _ = write!(out, r#"<w:{name} w:val="{kind}" w:sz="{eighths}" w:space="{space}" w:color="{}"/>"#, hex_color(edge.color));
}

fn paragraph_look(look: &ParagraphLook, size: i32) -> String {
    let mut out = String::new();
    if look.borders.iter().any(Edge::shown) {
        out.push_str("<w:pBdr>");
        for (name, edge) in [("top", look.borders[2]), ("left", look.borders[0]), ("bottom", look.borders[3]), ("right", look.borders[1])] {
            if edge.shown() {
                border(&mut out, name, &edge, 1);
            }
        }
        out.push_str("</w:pBdr>");
    }
    if let Some(fill) = look.fill {
        let _ = write!(out, r#"<w:shd w:val="clear" w:color="auto" w:fill="{}"/>"#, hex_color(fill));
    }
    if !look.tabs.is_empty() {
        out.push_str("<w:tabs>");
        for stop in &look.tabs {
            let kind = match stop.kind {
                TabKind::Left => "left",
                TabKind::Right => "right",
                TabKind::Center => "center",
                TabKind::Decimal => "decimal",
            };
            let _ = write!(out, r#"<w:tab w:val="{kind}"{} w:pos="{}"/>"#, if stop.dotted { r#" w:leader="dot""# } else { "" }, twips(stop.position));
        }
        out.push_str("</w:tabs>");
    }
    let (line, rule) = match look.line {
        // Hangul counts percent of the letters' size and Word of the font's own line, about 1.2 times it.
        LineSpacing::Percent(percent) => ((f64::from(percent) / 100.0 / 1.2 * 240.0).round().max(120.0) as i32, "auto"),
        LineSpacing::Fixed(height) => (twips(height), "exact"),
        LineSpacing::AtLeast(height) => (twips(height), "atLeast"),
        LineSpacing::Between(gap) => (twips(size + gap), "atLeast"),
    };
    let _ = write!(out, r#"<w:spacing w:before="{}" w:after="{}" w:line="{line}" w:lineRule="{rule}"/>"#, twips(look.before).max(0), twips(look.after).max(0));
    let hang = (-look.indent).max(0);
    let _ = write!(out, r#"<w:ind w:left="{}" w:right="{}" "#, twips(look.left + hang), twips(look.right));
    if hang > 0 {
        let _ = write!(out, r#"w:hanging="{}"/>"#, twips(hang));
    } else {
        let _ = write!(out, r#"w:firstLine="{}"/>"#, twips(look.indent));
    }
    let align = match look.align {
        Align::Justify => "both",
        Align::Left => "left",
        Align::Center => "center",
        Align::Right => "right",
        Align::Distribute => "distribute",
    };
    let _ = write!(out, r#"<w:jc w:val="{align}"/>"#);
    out
}

impl Writer<'_> {
    fn style_id(&mut self, paragraph: &FlowParagraph) -> Option<String> {
        if let Some(level) = paragraph.outline.map(|level| level.min(8)) {
            if !self.styles.iter().any(|(_, _, _, outline)| *outline == Some(level)) {
                self.styles.push((paragraph.style_name.clone(), paragraph.style.clone(), paragraph.look.clone(), Some(level)));
            }
            return Some(format!("Heading{}", level + 1));
        }
        let name = paragraph.style_name.trim();
        if name.is_empty() || matches!(name, "바탕글" | "Normal") {
            return None;
        }
        let index = self.styles.iter().position(|(known, _, _, outline)| known == name && outline.is_none()).unwrap_or_else(|| {
            self.styles.push((name.to_owned(), paragraph.style.clone(), paragraph.look.clone(), None));
            self.styles.len() - 1
        });
        Some(format!("Style{}", index + 1))
    }

    fn style_sheet(&self) -> String {
        let mut out = format!(
            r#"{DECLARATION}<w:styles {NAMES}><w:docDefaults><w:rPrDefault><w:rPr>{}<w:lang w:val="en-US" w:eastAsia="ko-KR" w:bidi="ar-SA"/></w:rPr></w:rPrDefault><w:pPrDefault/></w:docDefaults><w:style w:type="paragraph" w:default="1" w:styleId="Normal"><w:name w:val="Normal"/><w:qFormat/></w:style><w:style w:type="character" w:default="1" w:styleId="DefaultParagraphFont"><w:name w:val="Default Paragraph Font"/></w:style><w:style w:type="table" w:default="1" w:styleId="TableNormal"><w:name w:val="Normal Table"/><w:tblPr><w:tblInd w:w="0" w:type="dxa"/><w:tblCellMar><w:top w:w="0" w:type="dxa"/><w:left w:w="108" w:type="dxa"/><w:bottom w:w="0" w:type="dxa"/><w:right w:w="108" w:type="dxa"/></w:tblCellMar></w:tblPr></w:style>"#,
            letter_properties(&self.base),
        );
        for (index, (name, look, letters, outline)) in self.styles.iter().enumerate() {
            let (id, name, level) = match outline {
                Some(level) => (format!("Heading{}", level + 1), format!("heading {}", level + 1), format!(r#"<w:outlineLvl w:val="{level}"/>"#)),
                None => (format!("Style{}", index + 1), name.clone(), String::new()),
            };
            let _ = write!(out,
                r#"<w:style w:type="paragraph" w:customStyle="{}" w:styleId="{id}"><w:name w:val="{}"/><w:basedOn w:val="Normal"/><w:qFormat/><w:pPr>{}{level}</w:pPr><w:rPr>{}</w:rPr></w:style>"#,
                u8::from(outline.is_none()), escape(&name), paragraph_look(look, letters.size), letter_properties(letters),
            );
        }
        out.push_str("</w:styles>");
        out
    }

    fn numbering(&self) -> String {
        let mut out = format!("{DECLARATION}<w:numbering {NAMES}>");
        for (index, list) in self.flow.lists.iter().enumerate() {
            let _ = write!(out, r#"<w:abstractNum w:abstractNumId="{index}"><w:multiLevelType w:val="multilevel"/>"#);
            for place in 0..9u8 {
                let Some(level) = list.levels.get(usize::from(place)).or(list.levels.last().filter(|level| level.bullet.is_some())) else { break };
                let (format, text) = match level.bullet {
                    Some(mark) => ("bullet", mark.to_string()),
                    None => (number_format(&level.format), word_pattern(&level.pattern, place)),
                };
                let _ = write!(out,
                    r#"<w:lvl w:ilvl="{place}"><w:start w:val="{}"/><w:numFmt w:val="{format}"/><w:suff w:val="space"/><w:lvlText w:val="{}"/><w:lvlJc w:val="left"/></w:lvl>"#,
                    level.start.max(1), escape(&text),
                );
            }
            out.push_str("</w:abstractNum>");
        }
        for index in 0..self.flow.lists.len() {
            let _ = write!(out, r#"<w:num w:numId="{}"><w:abstractNumId w:val="{index}"/></w:num>"#, index + 1);
        }
        out.push_str("</w:numbering>");
        out
    }

    fn blocks(&mut self, blocks: &[Block], closed: bool) -> String {
        let mut out = String::new();
        for block in blocks {
            match block {
                Block::Paragraph(paragraph) => self.paragraph(&mut out, paragraph, ""),
                Block::Table(table) => self.table(&mut out, table),
            }
        }
        // A cell, header or note must end in a paragraph.
        if closed && blocks.is_empty() {
            out.push_str("<w:p/>");
        }
        out
    }

    fn paragraph(&mut self, out: &mut String, paragraph: &FlowParagraph, lead: &str) {
        out.push_str("<w:p><w:pPr>");
        if let Some(id) = self.style_id(paragraph) {
            let _ = write!(out, r#"<w:pStyle w:val="{id}"/>"#);
        }
        let look = &paragraph.style;
        on(out, look.keep_with_next, "keepNext");
        on(out, look.keep_lines, "keepLines");
        on(out, look.page_break_before || paragraph.page_break, "pageBreakBefore");
        let _ = write!(out, r#"<w:widowControl w:val="{}"/>"#, u8::from(look.widow_control));
        if let Some(mark) = &paragraph.list {
            let _ = write!(out, r#"<w:numPr><w:ilvl w:val="{}"/><w:numId w:val="{}"/></w:numPr>"#, mark.level.min(8), mark.list + 1);
        }
        out.push_str(&paragraph_look(look, paragraph.size()));
        let _ = write!(out, "<w:rPr>{}</w:rPr></w:pPr>{lead}", letter_properties(&paragraph.look));
        if paragraph.column_break {
            out.push_str(r#"<w:r><w:br w:type="column"/></w:r>"#);
        }
        let mut links: Vec<bool> = Vec::new();
        for inline in &paragraph.inlines {
            self.inline(out, inline, &mut links);
        }
        while let Some(open) = links.pop() {
            out.push_str(if open { "</w:hyperlink>" } else { "" });
        }
        out.push_str("</w:p>");
    }

    fn inline(&mut self, out: &mut String, inline: &Inline, links: &mut Vec<bool>) {
        match inline {
            Inline::Text(text, look) => {
                let _ = write!(out, "<w:r><w:rPr>{}</w:rPr>", letter_properties(look));
                for (index, line) in text.split('\n').enumerate() {
                    if index > 0 {
                        out.push_str("<w:br/>");
                    }
                    for (index, part) in line.split('\t').enumerate() {
                        if index > 0 {
                            out.push_str("<w:tab/>");
                        }
                        if !part.is_empty() {
                            let _ = write!(out, r#"<w:t xml:space="preserve">{}</w:t>"#, escape(part));
                        }
                    }
                }
                out.push_str("</w:r>");
            }
            Inline::Tab(look) => {
                let _ = write!(out, "<w:r><w:rPr>{}</w:rPr><w:tab/></w:r>", letter_properties(look));
            }
            Inline::LineBreak(look) => {
                let _ = write!(out, "<w:r><w:rPr>{}</w:rPr><w:br/></w:r>", letter_properties(look));
            }
            Inline::Picture(picture) => self.picture(out, picture),
            Inline::LinkStart(target) => {
                // Word links cannot hold one another.
                if links.iter().any(|open| *open) {
                    links.push(false);
                } else {
                    links.push(true);
                    match target.strip_prefix('#') {
                        Some(name) => {
                            let _ = write!(out, r#"<w:hyperlink w:anchor="{}" w:history="1">"#, escape(name));
                        }
                        None => {
                            let id = self.relations.add("hyperlink", target, true);
                            let _ = write!(out, r#"<w:hyperlink r:id="{id}" w:history="1">"#);
                        }
                    }
                }
            }
            Inline::LinkEnd => {
                if links.pop() == Some(true) {
                    out.push_str("</w:hyperlink>");
                }
            }
            Inline::Note { end, blocks, look } => self.note(out, *end, blocks, look),
            Inline::PageNumber(look) | Inline::PageCount(look) => {
                let field = if matches!(inline, Inline::PageNumber(_)) { "PAGE" } else { "NUMPAGES" };
                let _ = write!(out, r#"<w:fldSimple w:instr=" {field} "><w:r><w:rPr>{}</w:rPr><w:t>1</w:t></w:r></w:fldSimple>"#, letter_properties(look));
            }
            Inline::Bookmark(name) => {
                self.bookmarks += 1;
                let _ = write!(out, r#"<w:bookmarkStart w:id="{0}" w:name="{1}"/><w:bookmarkEnd w:id="{0}"/>"#, self.bookmarks, escape(name));
            }
            Inline::MemoStart(memo) => self.memo(out, memo),
            Inline::MemoEnd(id) => {
                if let Some(at) = self.memos.iter().position(|known| known == id) {
                    self.memos.remove(at);
                    let _ = write!(out, r#"<w:commentRangeEnd w:id="{id}"/><w:r><w:commentReference w:id="{id}"/></w:r>"#);
                }
            }
        }
    }

    /// A memo as a comment: its text goes to the comments' own part.
    fn memo(&mut self, out: &mut String, memo: &FlowMemo) {
        if self.in_note || self.no_memos {
            return;
        }
        self.no_memos = true;
        std::mem::swap(&mut self.relations, &mut self.note_relations[2]);
        let inside = self.blocks(&memo.blocks, true);
        std::mem::swap(&mut self.relations, &mut self.note_relations[2]);
        self.no_memos = false;
        let date = if memo.date.is_empty() { String::new() } else { format!(r#" w:date="{}""#, escape(&memo.date)) };
        let initials: String = memo.author.chars().take(1).collect();
        self.comments.push(format!(
            r#"<w:comment w:id="{}" w:author="{}"{date} w:initials="{}">{inside}</w:comment>"#, memo.id, escape(&memo.author), escape(&initials),
        ));
        self.memos.push(memo.id);
        let _ = write!(out, r#"<w:commentRangeStart w:id="{}"/>"#, memo.id);
    }

    fn note(&mut self, out: &mut String, end: bool, blocks: &[Block], look: &TextLook) {
        if self.in_note {
            return;
        }
        let tag = if end { "endnote" } else { "footnote" };
        let raised = letter_properties(&TextLook { superscript: true, subscript: false, ..look.clone() });
        let part = usize::from(end);
        self.in_note = true;
        // Pictures and links in a note are named from the notes' own part.
        std::mem::swap(&mut self.relations, &mut self.note_relations[part]);
        let mark = format!("<w:r><w:rPr>{raised}</w:rPr><w:{tag}Ref/></w:r>");
        let mut lead = Some(mark);
        let mut inside = String::new();
        for block in blocks {
            match block {
                Block::Paragraph(paragraph) => {
                    let paragraph = FlowParagraph { list: None, ..paragraph.clone() };
                    self.paragraph(&mut inside, &paragraph, &lead.take().unwrap_or_default());
                }
                Block::Table(table) => self.table(&mut inside, table),
            }
        }
        if let Some(mark) = lead {
            let _ = write!(inside, "<w:p>{mark}</w:p>");
        }
        std::mem::swap(&mut self.relations, &mut self.note_relations[part]);
        self.in_note = false;
        self.notes[part].push(inside);
        let _ = write!(out, r#"<w:r><w:rPr>{raised}</w:rPr><w:{tag}Reference w:id="{}"/></w:r>"#, self.notes[part].len());
    }

    fn picture(&mut self, out: &mut String, picture: &FlowPicture) {
        // Word crops by itself, so the whole picture goes in.
        let known = self.media.iter().find(|(image, ..)| *image == picture.image).map(|(_, path, _)| path.clone());
        let path = match known {
            Some(path) => path,
            None => {
                let Some((data, extension)) = self.flow.images.get(picture.image).and_then(|image| images::for_web(image, [0; 4])) else { return };
                let extension = if extension == "jpeg" { "jpg".to_owned() } else { extension };
                let path = format!("media/image{}.{extension}", self.media.len() + 1);
                self.media.push((picture.image, path.clone(), data));
                path
            }
        };
        let id = self.relations.add("image", &path, false);
        self.next += 1;
        let (number, width, height) = (self.next, emu(picture.width.max(100)), emu(picture.height.max(100)));
        let link = picture.link.as_deref().filter(|link| !link.starts_with('#')).map_or_else(String::new, |link| {
            format!(r#"<a:hlinkClick r:id="{}"/>"#, self.relations.add("hyperlink", link, true))
        });
        let [left, right, top, bottom] = picture.crop.map(|cut| cut * 100);
        let properties = format!(r#"<wp:docPr id="{number}" name="그림 {number}" descr="{}">{link}</wp:docPr>"#, escape(&picture.description));
        let graphic = format!(
            r#"<a:graphic><a:graphicData uri="http://schemas.openxmlformats.org/drawingml/2006/picture"><pic:pic><pic:nvPicPr><pic:cNvPr id="{number}" name="그림 {number}"/><pic:cNvPicPr/></pic:nvPicPr><pic:blipFill><a:blip r:embed="{id}"/><a:srcRect l="{left}" t="{top}" r="{right}" b="{bottom}"/><a:stretch><a:fillRect/></a:stretch></pic:blipFill><pic:spPr><a:xfrm><a:off x="0" y="0"/><a:ext cx="{width}" cy="{height}"/></a:xfrm><a:prstGeom prst="rect"><a:avLst/></a:prstGeom></pic:spPr></pic:pic></a:graphicData></a:graphic>"#
        );
        match picture.place {
            None => {
                let _ = write!(out, r#"<w:r><w:drawing><wp:inline distT="0" distB="0" distL="0" distR="0"><wp:extent cx="{width}" cy="{height}"/>{properties}{graphic}</wp:inline></w:drawing></w:r>"#);
            }
            Some(place) => {
                let (horizontal, vertical) = if place.from_paper { ("page", "page") } else { ("column", "paragraph") };
                let wrap = match place.wrap {
                    Wrap::Square => r#"<wp:wrapSquare wrapText="bothSides"/>"#,
                    Wrap::TopAndBottom => "<wp:wrapTopAndBottom/>",
                    _ => "<wp:wrapNone/>",
                };
                let _ = write!(out,
                    r#"<w:r><w:drawing><wp:anchor distT="0" distB="0" distL="114300" distR="114300" simplePos="0" relativeHeight="{number}" behindDoc="{}" locked="0" layoutInCell="1" allowOverlap="1"><wp:simplePos x="0" y="0"/><wp:positionH relativeFrom="{horizontal}"><wp:posOffset>{}</wp:posOffset></wp:positionH><wp:positionV relativeFrom="{vertical}"><wp:posOffset>{}</wp:posOffset></wp:positionV><wp:extent cx="{width}" cy="{height}"/><wp:effectExtent l="0" t="0" r="0" b="0"/>{wrap}{properties}{graphic}</wp:anchor></w:drawing></w:r>"#,
                    u8::from(place.wrap == Wrap::Behind), emu(place.x), emu(place.y),
                );
            }
        }
    }

    fn table(&mut self, out: &mut String, table: &FlowTable) {
        if table.caption_above {
            out.push_str(&self.blocks(&table.caption, false));
        }
        let align = match table.align {
            Align::Center => "center",
            Align::Right => "right",
            _ => "left",
        };
        let _ = write!(out, r#"<w:tbl><w:tblPr><w:tblW w:w="{}" w:type="dxa"/><w:jc w:val="{align}"/><w:tblLayout w:type="fixed"/></w:tblPr><w:tblGrid>"#, twips(table.width()));
        for width in &table.columns {
            let _ = write!(out, r#"<w:gridCol w:w="{}"/>"#, twips(*width));
        }
        out.push_str("</w:tblGrid>");
        for row in 0..table.rows {
            let header = table.repeat_header && (row == 0 || table.row_cells(row).first().is_some_and(|cell| cell.header));
            out.push_str("<w:tr><w:trPr>");
            if table.row_height(row) > 0 {
                let _ = write!(out, r#"<w:trHeight w:val="{}" w:hRule="atLeast"/>"#, twips(table.row_height(row)));
            }
            on(out, header, "tblHeader");
            out.push_str("</w:trPr>");
            for slot in table.row_slots(row) {
                let (cell, starts) = match slot {
                    RowSlot::Starts(cell) => (cell, true),
                    RowSlot::Continues(cell) => (cell, false),
                    RowSlot::Empty(column) => {
                        let _ = write!(out, r#"<w:tc><w:tcPr><w:tcW w:w="{}" w:type="dxa"/></w:tcPr><w:p/></w:tc>"#, twips(table.columns[usize::from(column)]));
                        continue;
                    }
                };
                let _ = write!(out, r#"<w:tc><w:tcPr><w:tcW w:w="{}" w:type="dxa"/>"#, twips(table.cell_width(cell)));
                if cell.column_span > 1 {
                    let _ = write!(out, r#"<w:gridSpan w:val="{}"/>"#, cell.column_span);
                }
                if cell.row_span > 1 {
                    out.push_str(if starts { r#"<w:vMerge w:val="restart"/>"# } else { "<w:vMerge/>" });
                }
                out.push_str("<w:tcBorders>");
                for (name, edge) in [("top", cell.borders[2]), ("left", cell.borders[0]), ("bottom", cell.borders[3]), ("right", cell.borders[1])] {
                    border(out, name, &edge, 0);
                }
                out.push_str("</w:tcBorders>");
                if let Some(fill) = cell.fill {
                    let _ = write!(out, r#"<w:shd w:val="clear" w:color="auto" w:fill="{}"/>"#, hex_color(fill));
                }
                out.push_str("<w:tcMar>");
                for (name, margin) in [("top", cell.margins[2]), ("left", cell.margins[0]), ("bottom", cell.margins[3]), ("right", cell.margins[1])] {
                    let _ = write!(out, r#"<w:{name} w:w="{}" w:type="dxa"/>"#, twips(margin).max(0));
                }
                let vertical = match cell.vertical {
                    CellAlign::Top => "top",
                    CellAlign::Center => "center",
                    CellAlign::Bottom => "bottom",
                };
                let _ = write!(out, r#"</w:tcMar><w:vAlign w:val="{vertical}"/></w:tcPr>"#);
                let inside = if starts { self.blocks(&cell.blocks, true) } else { "<w:p/>".to_owned() };
                let _ = write!(out, "{inside}</w:tc>");
            }
            out.push_str("</w:tr>");
        }
        // Two tables that touch become one in Word, and a cell must end in a paragraph.
        out.push_str(r#"</w:tbl><w:p><w:pPr><w:spacing w:before="0" w:after="0" w:line="20" w:lineRule="exact"/><w:rPr><w:sz w:val="2"/></w:rPr></w:pPr></w:p>"#);
        if !table.caption_above {
            out.push_str(&self.blocks(&table.caption, false));
        }
    }
}

/// Word's name for HWPX's number format.
fn number_format(format: &str) -> &'static str {
    match format {
        "CIRCLED_DIGIT" => "decimalEnclosedCircle",
        "ROMAN_CAPITAL" => "upperRoman",
        "ROMAN_SMALL" => "lowerRoman",
        "LATIN_CAPITAL" | "CIRCLED_LATIN_CAPITAL" => "upperLetter",
        "LATIN_SMALL" | "CIRCLED_LATIN_SMALL" => "lowerLetter",
        "HANGUL_SYLLABLE" | "CIRCLED_HANGUL_SYLLABLE" => "ganada",
        "HANGUL_JAMO" | "CIRCLED_HANGUL_JAMO" => "chosung",
        "HANGUL_PHONETIC" => "koreanDigital",
        "IDEOGRAPH" | "CIRCLED_IDEOGRAPH" => "ideographDigital",
        "DECAGON_CIRCLE" | "DECAGON_CIRCLE_HANJA" => "ideographTraditional",
        _ => "decimal",
    }
}

/// HWPX's name for Word's number format.
pub fn format_of_word(format: &str) -> &'static str {
    match format {
        "decimalEnclosedCircle" | "decimalEnclosedCircleChinese" => "CIRCLED_DIGIT",
        "upperRoman" => "ROMAN_CAPITAL",
        "lowerRoman" => "ROMAN_SMALL",
        "upperLetter" => "LATIN_CAPITAL",
        "lowerLetter" => "LATIN_SMALL",
        "ganada" => "HANGUL_SYLLABLE",
        "chosung" => "HANGUL_JAMO",
        "koreanDigital" | "koreanCounting" | "koreanLegal" => "HANGUL_PHONETIC",
        "ideographDigital" | "chineseCounting" | "japaneseCounting" => "IDEOGRAPH",
        "ideographTraditional" => "DECAGON_CIRCLE_HANJA",
        _ => "DIGIT",
    }
}

/// "^1." as Word's "%1."; "^n" names every level.
fn word_pattern(pattern: &str, level: u8) -> String {
    let mut out = String::new();
    let mut letters = pattern.chars().peekable();
    while let Some(letter) = letters.next() {
        match (letter, letters.peek().copied()) {
            ('^', Some(digit)) if digit.is_ascii_digit() => {
                letters.next();
                out.push('%');
                out.push(digit);
            }
            ('^', Some('n' | 'N')) => {
                letters.next();
                out.push_str(&(1..=level + 1).map(|place| format!("%{place}")).collect::<Vec<_>>().join("."));
            }
            (letter, _) => out.push(letter),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn flow_with_memo() -> Flow {
        let text = |text: &str| Inline::Text(text.into(), TextLook::default());
        let said = Block::Paragraph(FlowParagraph { inlines: vec![text("메모 글")], ..FlowParagraph::default() });
        let memo = FlowMemo { id: 1, author: "작성자".into(), date: "2026-12-21T09:30:00Z".into(), blocks: vec![said] };
        let first = FlowParagraph { inlines: vec![text("앞"), Inline::MemoStart(memo), text("가운데")], ..FlowParagraph::default() };
        let second = FlowParagraph { inlines: vec![text("다음"), Inline::MemoEnd(1), text("뒤")], ..FlowParagraph::default() };
        Flow { sections: vec![FlowSection { blocks: vec![Block::Paragraph(first), Block::Paragraph(second)], ..FlowSection::default() }], ..Flow::default() }
    }

    /// Where the memos begin and end, with the text between.
    fn told(mut flow: Flow) -> String {
        flow.settle_memos();
        let mut out = String::new();
        flow.each_paragraph(&mut |paragraph| {
            for inline in &paragraph.inlines {
                match inline {
                    Inline::Text(text, _) => out.push_str(text),
                    Inline::MemoStart(memo) => out.push_str(&format!("<{} {}>", memo.author, &memo.date[..19])),
                    Inline::MemoEnd(_) => out.push_str("</>"),
                    _ => {}
                }
            }
            out.push('|');
        });
        out
    }

    #[test]
    fn a_memo_goes_out_and_comes_back_in_word_and_open_documents() {
        // Its own text is told where it begins, before the rest of the paragraph's blocks.
        let word = told(super::super::docx_read::read(&write(&flow_with_memo()).unwrap()).unwrap());
        let open = told(super::super::odt_read::read(&super::super::odt_write::write(&flow_with_memo()).unwrap()).unwrap());
        for read in [word, open] {
            assert_eq!(read, "앞<작성자 2026-12-21T09:30:00>가운데|메모 글|다음</>뒤|");
        }
    }
}
