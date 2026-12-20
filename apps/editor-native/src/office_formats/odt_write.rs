//! A [`Flow`] written as an OpenDocument text (ODT, ODF 1.2).
use std::fmt::Write as _;

use super::flow::*;
use super::images;
use super::package::PackageWriter;

const DECLARATION: &str = r#"<?xml version="1.0" encoding="UTF-8"?>"#;
const NAMES: &str = concat!(
    r#"xmlns:office="urn:oasis:names:tc:opendocument:xmlns:office:1.0" xmlns:style="urn:oasis:names:tc:opendocument:xmlns:style:1.0""#,
    r#" xmlns:text="urn:oasis:names:tc:opendocument:xmlns:text:1.0" xmlns:table="urn:oasis:names:tc:opendocument:xmlns:table:1.0""#,
    r#" xmlns:draw="urn:oasis:names:tc:opendocument:xmlns:drawing:1.0" xmlns:fo="urn:oasis:names:tc:opendocument:xmlns:xsl-fo-compatible:1.0""#,
    r#" xmlns:xlink="http://www.w3.org/1999/xlink" xmlns:dc="http://purl.org/dc/elements/1.1/" xmlns:meta="urn:oasis:names:tc:opendocument:xmlns:meta:1.0""#,
    r#" xmlns:svg="urn:oasis:names:tc:opendocument:xmlns:svg-compatible:1.0" office:version="1.2""#,
);

/// What a paragraph style holds besides its look: the page it starts, a break before it, its style's name.
type ParagraphKey = (ParagraphLook, TextLook, Option<String>, u8, String);

struct Writer<'a> {
    flow: &'a Flow,
    letters: Vec<TextLook>,
    paragraphs: Vec<ParagraphKey>,
    named: Vec<(String, ParagraphLook, TextLook, Option<u8>)>,
    fonts: Vec<String>,
    others: String,
    count: u32,
    media: Vec<(usize, [i32; 4], String, Vec<u8>)>,
    notes: u32,
    /// The master page the next paragraph must start.
    master: Option<String>,
    /// Styles of headers and footers belong to styles.xml.
    prefix: &'static str,
}

fn points(length: i32) -> String {
    format!("{:.3}pt", f64::from(length) / 100.0)
}

fn index_of<T: PartialEq>(list: &mut Vec<T>, item: T) -> usize {
    list.iter().position(|known| *known == item).unwrap_or_else(|| {
        list.push(item);
        list.len() - 1
    })
}

pub fn write(flow: &Flow) -> Option<Vec<u8>> {
    let mut writer = Writer {
        flow, letters: Vec::new(), paragraphs: Vec::new(), named: Vec::new(), fonts: Vec::new(), others: String::new(), count: 0, media: Vec::new(),
        notes: 0, master: None, prefix: "",
    };
    let empty = [FlowSection { blocks: vec![Block::Paragraph(FlowParagraph::default())], ..FlowSection::default() }];
    let sections = if flow.sections.is_empty() { &empty[..] } else { &flow.sections[..] };

    // Headers and footers go with their pages into styles.xml, under style names of their own.
    writer.prefix = "M";
    let mut layouts = String::new();
    let mut masters = String::new();
    for (index, section) in sections.iter().enumerate() {
        let page = &section.page;
        let (head, foot) = (!section.headers.is_empty(), !section.footers.is_empty());
        let _ = write!(layouts,
            r#"<style:page-layout style:name="PL{index}"><style:page-layout-properties fo:page-width="{}" fo:page-height="{}" style:print-orientation="{}" fo:margin-left="{}" fo:margin-right="{}" fo:margin-top="{}" fo:margin-bottom="{}"/>"#,
            points(page.width), points(page.height), if page.landscape() { "landscape" } else { "portrait" }, points(page.left), points(page.right),
            points(if head { page.header } else { page.top }), points(if foot { page.footer } else { page.bottom }),
        );
        if head {
            let _ = write!(layouts, r#"<style:header-style><style:header-footer-properties fo:min-height="{}" fo:margin-bottom="0pt" style:dynamic-spacing="true"/></style:header-style>"#, points((page.top - page.header).max(0)));
        }
        if foot {
            let _ = write!(layouts, r#"<style:footer-style><style:header-footer-properties fo:min-height="{}" fo:margin-top="0pt" style:dynamic-spacing="true"/></style:footer-style>"#, points((page.bottom - page.footer).max(0)));
        }
        layouts.push_str("</style:page-layout>");
        let name = if index == 0 { "Standard".to_owned() } else { format!("Section{index}") };
        let _ = write!(masters, r#"<style:master-page style:name="{name}" style:page-layout-name="PL{index}">"#);
        for (tag, list) in [("header", &section.headers), ("footer", &section.footers)] {
            let even = list.iter().find(|(kind, _)| *kind == PageKind::Even);
            let usual = list.iter().find(|(kind, _)| *kind != PageKind::Even).or(even);
            for (tag, part) in [(tag.to_owned(), usual), (format!("{tag}-left"), even)] {
                if let Some((_, blocks)) = part {
                    let inside = writer.blocks(blocks);
                    let _ = write!(masters, "<style:{tag}>{inside}</style:{tag}>");
                }
            }
        }
        masters.push_str("</style:master-page>");
    }
    let page_styles = writer.automatic();
    let page_lists = writer.lists();

    writer.prefix = "";
    writer.letters.clear();
    writer.paragraphs.clear();
    let mut body = String::new();
    for (index, section) in sections.iter().enumerate() {
        if index > 0 || section.first_page_number.is_some() {
            writer.master = Some(if index == 0 { "Standard".to_owned() } else { format!("Section{index}") });
        }
        if section.page.columns > 1 {
            // The page is started by a line outside the columns: a section cannot name one.
            if writer.master.is_some() {
                writer.paragraph(&mut body, &super::hwpx_read::page_break_paragraph());
            }
            let _ = write!(writer.others,
                r#"<style:style style:name="Columns{index}" style:family="section"><style:section-properties><style:columns fo:column-count="{}" fo:column-gap="{}"/></style:section-properties></style:style>"#,
                section.page.columns, points(section.page.column_gap),
            );
            let inside = writer.blocks(&section.blocks);
            let _ = write!(body, r#"<text:section text:style-name="Columns{index}" text:name="Columns{index}">{inside}</text:section>"#);
        } else {
            body.push_str(&writer.blocks(&section.blocks));
        }
    }
    let body_styles = writer.automatic();

    let mut package = PackageWriter::new(Some("application/vnd.oasis.opendocument.text"));
    let faces: String = writer.fonts.iter().map(|font| {
        let name = escape(font);
        format!(r#"<style:font-face style:name="{name}" svg:font-family="'{name}'"/>"#)
    }).collect();
    let lists = writer.lists();
    package.add("content.xml", format!(
        r#"{DECLARATION}<office:document-content {NAMES}><office:font-face-decls>{faces}</office:font-face-decls><office:automatic-styles>{body_styles}{lists}</office:automatic-styles><office:body><office:text>{body}</office:text></office:body></office:document-content>"#
    ).as_bytes());
    let mut named = String::new();
    for (name, look, letters, outline) in &writer.named {
        let _ = write!(named, r#"<style:style style:name="{}" style:display-name="{}" style:family="paragraph" style:parent-style-name="Standard"{}>{}</style:style>"#,
            style_name(name), escape(name), outline.map_or_else(String::new, |level| format!(r#" style:default-outline-level="{}""#, level + 1)),
            properties(look, letters, 0));
    }
    let base = TextLook::default();
    package.add("styles.xml", format!(
        r#"{DECLARATION}<office:document-styles {NAMES}><office:font-face-decls>{faces}</office:font-face-decls><office:styles><style:default-style style:family="paragraph"><style:paragraph-properties style:tab-stop-distance="40pt"/>{}</style:default-style><style:style style:name="Standard" style:family="paragraph"/>{named}<text:notes-configuration text:note-class="footnote" style:num-format="1" style:num-suffix=")" text:start-value="0" text:footnotes-position="page"/><text:notes-configuration text:note-class="endnote" style:num-format="1" style:num-suffix=")" text:start-value="0"/></office:styles><office:automatic-styles>{layouts}{page_styles}{page_lists}</office:automatic-styles><office:master-styles>{masters}</office:master-styles></office:document-styles>"#,
        text_properties(&base),
    ).as_bytes());
    package.add("meta.xml", format!(
        r#"{DECLARATION}<office:document-meta {NAMES}><office:meta><meta:generator>Jueony</meta:generator><dc:title>{}</dc:title></office:meta></office:document-meta>"#, escape(&flow.title),
    ).as_bytes());
    let mut manifest = String::from(r#"<manifest:file-entry manifest:full-path="/" manifest:version="1.2" manifest:media-type="application/vnd.oasis.opendocument.text"/>"#);
    for part in ["content.xml", "styles.xml", "meta.xml"] {
        let _ = write!(manifest, r#"<manifest:file-entry manifest:full-path="{part}" manifest:media-type="text/xml"/>"#);
    }
    for (_, _, path, data) in &writer.media {
        package.add_picture(path, data);
        let kind = super::hwpx_write::media_type(path.rsplit('.').next().unwrap_or_default());
        let _ = write!(manifest, r#"<manifest:file-entry manifest:full-path="{path}" manifest:media-type="{kind}"/>"#);
    }
    package.add("META-INF/manifest.xml", format!(
        r#"{DECLARATION}<manifest:manifest xmlns:manifest="urn:oasis:names:tc:opendocument:xmlns:manifest:1.0" manifest:version="1.2">{manifest}</manifest:manifest>"#
    ).as_bytes());
    package.finish()
}

/// A style's name as ODF allows it in an identifier.
fn style_name(name: &str) -> String {
    let mut out = String::from("S_");
    for letter in name.chars() {
        if letter.is_alphanumeric() { out.push(letter); } else { let _ = write!(out, "_{:x}_", letter as u32); }
    }
    out
}

fn edge(name: &str, edge: &Edge) -> String {
    let kind = match edge.kind {
        EdgeKind::None => return format!(r#" fo:{name}="none""#),
        EdgeKind::Solid => "solid",
        EdgeKind::Dash => "dashed",
        EdgeKind::Dot => "dotted",
        EdgeKind::Double => "double",
    };
    let width = f64::from(edge.width) / 100.0 * 72.0 / 25.4;
    format!(r#" fo:{name}="{:.2}pt {kind} {}""#, if edge.kind == EdgeKind::Double { width.max(2.25) } else { width.max(0.25) }, css_color(edge.color))
}

fn text_properties(look: &TextLook) -> String {
    let (latin, hangul) = (escape(&look.latin_font), escape(&look.font));
    let size = points(look.size);
    let mut out = format!(
        r#"<style:text-properties style:font-name="{latin}" style:font-name-asian="{hangul}" style:font-name-complex="{latin}" fo:font-size="{size}" style:font-size-asian="{size}" fo:color="{}" fo:language="en" fo:country="US" style:language-asian="ko" style:country-asian="KR""#,
        css_color(look.color),
    );
    let weight = if look.bold { "bold" } else { "normal" };
    let slant = if look.italic { "italic" } else { "normal" };
    let _ = write!(out, r#" fo:font-weight="{weight}" style:font-weight-asian="{weight}" fo:font-style="{slant}" style:font-style-asian="{slant}""#);
    if look.underline != Underline::None {
        let (style, kind) = match look.underline {
            Underline::Double => ("solid", "double"),
            Underline::Dotted => ("dotted", "single"),
            Underline::Dashed => ("dash", "single"),
            Underline::Wave => ("wave", "single"),
            _ => ("solid", "single"),
        };
        let _ = write!(out, r#" style:text-underline-style="{style}" style:text-underline-type="{kind}" style:text-underline-width="auto" style:text-underline-color="{}""#,
            look.underline_color.map_or_else(|| "font-color".to_owned(), css_color));
    }
    if look.strike {
        out.push_str(r#" style:text-line-through-style="solid" style:text-line-through-type="single""#);
    }
    if let Some(shade) = look.shade {
        let _ = write!(out, r#" fo:background-color="{}""#, css_color(shade));
    }
    if look.superscript || look.subscript {
        out.push_str(if look.superscript { r#" style:text-position="super 64%""# } else { r#" style:text-position="sub 64%""# });
    } else if look.offset != 0 {
        let _ = write!(out, r#" style:text-position="{}% 100%""#, -look.offset);
    }
    if look.spacing != 0 {
        let _ = write!(out, r#" fo:letter-spacing="{}""#, points(look.size * look.spacing / 100));
    }
    if look.ratio != 100 {
        let _ = write!(out, r#" style:text-scale="{}%""#, look.ratio);
    }
    if look.outline {
        out.push_str(r#" style:text-outline="true""#);
    }
    if look.shadow {
        out.push_str(r#" fo:text-shadow="1pt 1pt""#);
    }
    if look.emboss || look.engrave {
        let _ = write!(out, r#" style:font-relief="{}""#, if look.emboss { "embossed" } else { "engraved" });
    }
    out.push_str("/>");
    out
}

/// `starts` is 1 for a new page and 2 for a new column.
fn properties(look: &ParagraphLook, letters: &TextLook, starts: u8) -> String {
    let align = match look.align {
        Align::Justify | Align::Distribute => "justify",
        Align::Left => "start",
        Align::Center => "center",
        Align::Right => "end",
    };
    let hang = (-look.indent).max(0);
    let mut out = format!(
        r#"<style:paragraph-properties fo:text-align="{align}" fo:margin-left="{}" fo:margin-right="{}" fo:text-indent="{}" fo:margin-top="{}" fo:margin-bottom="{}""#,
        points(look.left + hang), points(look.right), points(look.indent), points(look.before), points(look.after),
    );
    if look.align == Align::Distribute {
        out.push_str(r#" fo:text-align-last="justify""#);
    }
    let _ = match look.line {
        // As for Word: percent of the font's line, about 1.2 times the letters' size.
        LineSpacing::Percent(percent) => write!(out, r#" fo:line-height="{}%""#, (f64::from(percent) / 1.2).round()),
        LineSpacing::Fixed(height) => write!(out, r#" fo:line-height="{}""#, points(height)),
        LineSpacing::AtLeast(height) => write!(out, r#" style:line-height-at-least="{}""#, points(height)),
        LineSpacing::Between(gap) => write!(out, r#" style:line-spacing="{}""#, points(gap)),
    };
    if starts == 1 || look.page_break_before {
        out.push_str(r#" fo:break-before="page""#);
    } else if starts == 2 {
        out.push_str(r#" fo:break-before="column""#);
    }
    if look.keep_with_next {
        out.push_str(r#" fo:keep-with-next="always""#);
    }
    if look.keep_lines {
        out.push_str(r#" fo:keep-together="always""#);
    }
    if look.widow_control {
        out.push_str(r#" fo:widows="2" fo:orphans="2""#);
    }
    if let Some(fill) = look.fill {
        let _ = write!(out, r#" fo:background-color="{}""#, css_color(fill));
    }
    if look.borders.iter().any(Edge::shown) {
        for (name, side) in ["border-left", "border-right", "border-top", "border-bottom"].into_iter().zip(&look.borders) {
            out.push_str(&edge(name, side));
        }
    }
    out.push('>');
    if !look.tabs.is_empty() {
        out.push_str("<style:tab-stops>");
        for stop in &look.tabs {
            let kind = match stop.kind {
                TabKind::Left => "left",
                TabKind::Right => "right",
                TabKind::Center => "center",
                TabKind::Decimal => r#"char" style:char="."#,
            };
            let _ = write!(out, r#"<style:tab-stop style:position="{}" style:type="{kind}"{}/>"#, points(stop.position),
                if stop.dotted { r#" style:leader-style="dotted" style:leader-text=".""# } else { "" });
        }
        out.push_str("</style:tab-stops>");
    }
    out.push_str("</style:paragraph-properties>");
    out.push_str(&text_properties(letters));
    out
}

impl Writer<'_> {
    /// The styles gathered since the last call, as XML.
    fn automatic(&mut self) -> String {
        let mut out = std::mem::take(&mut self.others);
        let prefix = self.prefix;
        for (index, look) in self.letters.iter().enumerate() {
            let _ = write!(out, r#"<style:style style:name="{prefix}T{index}" style:family="text">{}</style:style>"#, text_properties(look));
        }
        for (index, (look, letters, master, starts, parent)) in self.paragraphs.iter().enumerate() {
            let parent = if parent.is_empty() { "Standard".to_owned() } else { style_name(parent) };
            let master = master.as_deref().map_or_else(String::new, |master| format!(r#" style:master-page-name="{master}""#));
            let _ = write!(out, r#"<style:style style:name="{prefix}P{index}" style:family="paragraph" style:parent-style-name="{parent}"{master}>{}</style:style>"#,
                properties(look, letters, *starts));
        }
        for look in self.letters.iter().chain(self.paragraphs.iter().map(|(_, look, ..)| look)) {
            for font in [&look.font, &look.latin_font] {
                if !self.fonts.contains(font) {
                    self.fonts.push(font.clone());
                }
            }
        }
        out
    }

    fn lists(&self) -> String {
        let mut out = String::new();
        for (index, list) in self.flow.lists.iter().enumerate() {
            let _ = write!(out, r#"<text:list-style style:name="{}L{index}">"#, self.prefix);
            for place in 0..10u8 {
                let Some(level) = list.level(place) else { break };
                let room = r#"<style:list-level-properties text:list-level-position-and-space-mode="label-alignment"><style:list-level-label-alignment text:label-followed-by="space"/></style:list-level-properties>"#;
                match level.bullet {
                    Some(mark) => {
                        let _ = write!(out, r#"<text:list-level-style-bullet text:level="{}" text:bullet-char="{}">{room}</text:list-level-style-bullet>"#, place + 1, escape(&mark.to_string()));
                    }
                    None => {
                        // ODF keeps what comes before and after the number, and how many levels it shows.
                        let first = level.pattern.find('^').unwrap_or(level.pattern.len());
                        let last = level.pattern.rfind('^').map_or(level.pattern.len(), |at| (at + 2).min(level.pattern.len()));
                        let shown = level.pattern.matches('^').count().max(1);
                        let _ = write!(out,
                            r#"<text:list-level-style-number text:level="{}" style:num-format="{}" style:num-prefix="{}" style:num-suffix="{}" text:display-levels="{shown}" text:start-value="{}">{room}</text:list-level-style-number>"#,
                            place + 1, if level.pattern.contains('^') { number_format(&level.format) } else { "" },
                            escape(&level.pattern[..first]), escape(level.pattern.get(last..).unwrap_or_default()), level.start.max(1),
                        );
                    }
                }
            }
            out.push_str("</text:list-style>");
        }
        out
    }

    fn letter(&mut self, look: &TextLook) -> String {
        format!("{}T{}", self.prefix, index_of(&mut self.letters, look.clone()))
    }

    fn blocks(&mut self, blocks: &[Block]) -> String {
        let mut out = String::new();
        let mut last: Option<usize> = None;
        for block in blocks {
            match block {
                Block::Paragraph(paragraph) => {
                    if let Some(mark) = &paragraph.list {
                        let depth = usize::from(mark.level.min(9)) + 1;
                        let go_on = if last == Some(mark.list) { r#" text:continue-numbering="true""# } else { "" };
                        let _ = write!(out, r#"<text:list text:style-name="{}L{}"{go_on}>"#, self.prefix, mark.list);
                        out.push_str(&"<text:list-item><text:list>".repeat(depth - 1));
                        let _ = write!(out, r#"<text:list-item text:start-value="{}">"#, mark.number.max(1));
                        self.paragraph(&mut out, paragraph);
                        out.push_str("</text:list-item>");
                        out.push_str(&"</text:list></text:list-item>".repeat(depth - 1));
                        out.push_str("</text:list>");
                        last = Some(mark.list);
                    } else {
                        self.paragraph(&mut out, paragraph);
                    }
                }
                Block::Table(table) => self.table(&mut out, table),
            }
        }
        if blocks.is_empty() {
            out.push_str("<text:p/>");
        }
        out
    }

    fn paragraph(&mut self, out: &mut String, paragraph: &FlowParagraph) {
        let name = match (paragraph.style_name.trim(), paragraph.outline) {
            ("", Some(level)) => format!("개요 {}", level + 1),
            ("바탕글" | "Normal" | "Standard", None) => String::new(),
            (name, _) => name.to_owned(),
        };
        if !name.is_empty() && !self.named.iter().any(|(known, ..)| *known == name) {
            self.named.push((name.clone(), paragraph.style.clone(), paragraph.look.clone(), paragraph.outline));
        }
        let starts = if paragraph.page_break { 1 } else { u8::from(paragraph.column_break) * 2 };
        let master = self.master.take();
        let starts = if master.is_some() { 0 } else { starts };
        let key = (paragraph.style.clone(), paragraph.look.clone(), master, starts, name);
        let index = index_of(&mut self.paragraphs, key);
        let (open, close) = match paragraph.outline {
            Some(level) => (format!(r#"text:h text:outline-level="{}""#, level + 1), "text:h"),
            None => ("text:p".to_owned(), "text:p"),
        };
        let _ = write!(out, r#"<{open} text:style-name="{}P{index}">"#, self.prefix);
        let mut links = 0;
        for inline in &paragraph.inlines {
            match inline {
                Inline::Text(text, look) => {
                    let style = self.letter(look);
                    let _ = write!(out, r#"<text:span text:style-name="{style}">{}</text:span>"#, spaced(text));
                }
                Inline::Tab(_) => out.push_str("<text:tab/>"),
                Inline::LineBreak(_) => out.push_str("<text:line-break/>"),
                Inline::Picture(picture) => self.picture(out, picture),
                Inline::LinkStart(target) => {
                    links += 1;
                    let _ = write!(out, r#"<text:a xlink:type="simple" xlink:href="{}">"#, escape(target));
                }
                Inline::LinkEnd => {
                    if links > 0 {
                        links -= 1;
                        out.push_str("</text:a>");
                    }
                }
                Inline::Note { end, blocks, .. } => {
                    self.notes += 1;
                    let kind = if *end { "endnote" } else { "footnote" };
                    let plain: Vec<Block> = blocks.iter().map(|block| match block {
                        Block::Paragraph(paragraph) => Block::Paragraph(FlowParagraph { list: None, outline: None, ..paragraph.clone() }),
                        table => table.clone(),
                    }).collect();
                    let number = self.notes;
                    let inside = self.blocks(&plain);
                    let _ = write!(out, r#"<text:note text:id="note{number}" text:note-class="{kind}"><text:note-citation>{number}</text:note-citation><text:note-body>{inside}</text:note-body></text:note>"#);
                }
                Inline::PageNumber(look) => {
                    let style = self.letter(look);
                    let _ = write!(out, r#"<text:span text:style-name="{style}"><text:page-number text:select-page="current">1</text:page-number></text:span>"#);
                }
                Inline::PageCount(look) => {
                    let style = self.letter(look);
                    let _ = write!(out, r#"<text:span text:style-name="{style}"><text:page-count>1</text:page-count></text:span>"#);
                }
                Inline::Bookmark(name) => {
                    let _ = write!(out, r#"<text:bookmark text:name="{}"/>"#, escape(name));
                }
                Inline::MemoStart(memo) => {
                    // An annotation holds paragraphs of text and nothing else.
                    let plain: Vec<Block> = memo.blocks.iter().filter_map(|block| match block {
                        Block::Paragraph(paragraph) => Some(Block::Paragraph(FlowParagraph {
                            list: None, outline: None, page_break: false, column_break: false, style_name: String::new(), look: paragraph.look.clone(), style: paragraph.style.clone(),
                            inlines: paragraph.inlines.iter().filter(|inline| matches!(inline, Inline::Text(..) | Inline::Tab(_) | Inline::LineBreak(_))).cloned().collect(),
                        })),
                        Block::Table(_) => None,
                    }).collect();
                    let inside = self.blocks(&plain);
                    let date = memo.date.trim_end_matches('Z');
                    let date = if date.is_empty() { String::new() } else { format!("<dc:date>{}</dc:date>", escape(date)) };
                    let _ = write!(out, r#"<office:annotation office:name="memo{}"><dc:creator>{}</dc:creator>{date}{inside}</office:annotation>"#, memo.id, escape(&memo.author));
                }
                Inline::MemoEnd(id) => {
                    let _ = write!(out, r#"<office:annotation-end office:name="memo{id}"/>"#);
                }
            }
        }
        out.push_str(&"</text:a>".repeat(links));
        let _ = write!(out, "</{close}>");
    }

    fn picture(&mut self, out: &mut String, picture: &FlowPicture) {
        let known = self.media.iter().find(|(image, crop, ..)| *image == picture.image && *crop == picture.crop).map(|(_, _, path, _)| path.clone());
        let path = match known {
            Some(path) => path,
            None => {
                let Some((data, extension)) = self.flow.images.get(picture.image).and_then(|image| images::for_web(image, picture.crop)) else { return };
                let path = format!("Pictures/image{}.{extension}", self.media.len() + 1);
                self.media.push((picture.image, picture.crop, path.clone(), data));
                path
            }
        };
        self.count += 1;
        let name = format!("{}G{}", self.prefix, self.count);
        let (anchor, place, graphic) = match picture.place {
            None => ("as-char", String::new(), r#"style:vertical-pos="bottom" style:vertical-rel="baseline""#.to_owned()),
            Some(place) => {
                let wrap = match place.wrap {
                    Wrap::Square => r#"style:wrap="parallel""#,
                    Wrap::TopAndBottom => r#"style:wrap="none""#,
                    Wrap::Behind => r#"style:wrap="run-through" style:run-through="background""#,
                    Wrap::InFront => r#"style:wrap="run-through" style:run-through="foreground""#,
                };
                let from = if place.from_paper { "page" } else { "paragraph" };
                (
                    if place.from_paper { "char" } else { "paragraph" }, format!(r#" svg:x="{}" svg:y="{}""#, points(place.x), points(place.y)),
                    format!(r#"{wrap} style:horizontal-pos="from-left" style:horizontal-rel="{from}" style:vertical-pos="from-top" style:vertical-rel="{from}""#),
                )
            }
        };
        let _ = write!(self.others, r#"<style:style style:name="{name}" style:family="graphic"><style:graphic-properties {graphic}/></style:style>"#);
        if let Some(link) = &picture.link {
            let _ = write!(out, r#"<draw:a xlink:type="simple" xlink:href="{}">"#, escape(link));
        }
        let _ = write!(out,
            r#"<draw:frame draw:style-name="{name}" draw:name="{name}" text:anchor-type="{anchor}"{place} svg:width="{}" svg:height="{}"><draw:image xlink:href="{path}" xlink:type="simple" xlink:show="embed" xlink:actuate="onLoad"/><svg:desc>{}</svg:desc></draw:frame>"#,
            points(picture.width), points(picture.height), escape(&picture.description),
        );
        if picture.link.is_some() {
            out.push_str("</draw:a>");
        }
    }

    fn table(&mut self, out: &mut String, table: &FlowTable) {
        if table.caption_above && !table.caption.is_empty() {
            out.push_str(&self.blocks(&table.caption));
        }
        self.count += 1;
        let name = format!("{}Table{}", self.prefix, self.count);
        let align = match table.align {
            Align::Center => "center",
            Align::Right => "right",
            _ => "left",
        };
        let master = self.master.take().map_or_else(String::new, |master| format!(r#" style:master-page-name="{master}""#));
        let _ = write!(self.others,
            r#"<style:style style:name="{name}" style:family="table"{master}><style:table-properties style:width="{}" table:align="{align}" table:border-model="collapsing"/></style:style>"#,
            points(table.width()));
        let _ = write!(out, r#"<table:table table:name="{name}" table:style-name="{name}">"#);
        for (index, width) in table.columns.iter().enumerate() {
            let _ = write!(self.others, r#"<style:style style:name="{name}.C{index}" style:family="table-column"><style:table-column-properties style:column-width="{}"/></style:style>"#, points(*width));
            let _ = write!(out, r#"<table:table-column table:style-name="{name}.C{index}"/>"#);
        }
        let head = if table.repeat_header {
            (0..table.rows).take_while(|row| *row == 0 || table.row_cells(*row).first().is_some_and(|cell| cell.header)).count() as u16
        } else {
            0
        };
        for row in 0..table.rows {
            if row == 0 && head > 0 {
                out.push_str("<table:table-header-rows>");
            }
            let _ = write!(self.others, r#"<style:style style:name="{name}.R{row}" style:family="table-row"><style:table-row-properties style:min-row-height="{}"/></style:style>"#, points(table.row_height(row)));
            let _ = write!(out, r#"<table:table-row table:style-name="{name}.R{row}">"#);
            for slot in table.row_slots(row) {
                let cell = match slot {
                    RowSlot::Starts(cell) => cell,
                    RowSlot::Continues(cell) => {
                        out.push_str(&"<table:covered-table-cell/>".repeat(usize::from(cell.column_span.max(1))));
                        continue;
                    }
                    RowSlot::Empty(_) => {
                        out.push_str("<table:table-cell><text:p/></table:table-cell>");
                        continue;
                    }
                };
                let style = format!("{name}.{row}.{}", cell.column);
                let vertical = match cell.vertical {
                    CellAlign::Top => "top",
                    CellAlign::Center => "middle",
                    CellAlign::Bottom => "bottom",
                };
                let mut looks = format!(r#"style:vertical-align="{vertical}""#);
                for (side, margin) in ["left", "right", "top", "bottom"].into_iter().zip(cell.margins) {
                    let _ = write!(looks, r#" fo:padding-{side}="{}""#, points(margin.max(0)));
                }
                for (side, line) in ["border-left", "border-right", "border-top", "border-bottom"].into_iter().zip(&cell.borders) {
                    looks.push_str(&edge(side, line));
                }
                if let Some(fill) = cell.fill {
                    let _ = write!(looks, r#" fo:background-color="{}""#, css_color(fill));
                }
                let _ = write!(self.others, r#"<style:style style:name="{style}" style:family="table-cell"><style:table-cell-properties {looks}/></style:style>"#);
                let inside = self.blocks(&cell.blocks);
                let _ = write!(out, r#"<table:table-cell table:style-name="{style}" table:number-columns-spanned="{}" table:number-rows-spanned="{}" office:value-type="string">{inside}</table:table-cell>"#,
                    cell.column_span.max(1), cell.row_span.max(1));
                out.push_str(&"<table:covered-table-cell/>".repeat(usize::from(cell.column_span.max(1)) - 1));
            }
            out.push_str("</table:table-row>");
            if row + 1 == head {
                out.push_str("</table:table-header-rows>");
            }
        }
        out.push_str("</table:table>");
        if !table.caption_above && !table.caption.is_empty() {
            out.push_str(&self.blocks(&table.caption));
        }
    }
}

/// Text with its runs of spaces, tabs and line ends as ODF's elements.
fn spaced(text: &str) -> String {
    let mut out = String::new();
    let mut letters = text.chars().peekable();
    let mut first = true;
    while let Some(letter) = letters.next() {
        match letter {
            ' ' => {
                let mut count = 1;
                while letters.next_if_eq(&' ').is_some() {
                    count += 1;
                }
                // One space between letters stands as it is.
                if !first && letters.peek().is_some() {
                    out.push(' ');
                    count -= 1;
                }
                if count > 0 {
                    let _ = write!(out, r#"<text:s text:c="{count}"/>"#);
                }
            }
            '\t' => out.push_str("<text:tab/>"),
            '\n' => out.push_str("<text:line-break/>"),
            letter => out.push_str(&escape(letter.encode_utf8(&mut [0; 4]))),
        }
        first = false;
    }
    out
}

fn number_format(format: &str) -> &'static str {
    match format {
        "ROMAN_CAPITAL" => "I",
        "ROMAN_SMALL" => "i",
        "LATIN_CAPITAL" => "A",
        "LATIN_SMALL" => "a",
        "CIRCLED_DIGIT" => "①, ②, ③, ...",
        "HANGUL_SYLLABLE" => "가, 나, 다, ...",
        "CIRCLED_HANGUL_SYLLABLE" => "㉮, ㉯, ㉰, ...",
        "HANGUL_JAMO" => "ㄱ, ㄴ, ㄷ, ...",
        "CIRCLED_HANGUL_JAMO" => "㉠, ㉡, ㉢, ...",
        "HANGUL_PHONETIC" => "일, 이, 삼, ...",
        "IDEOGRAPH" => "一, 二, 三, ...",
        _ => "1",
    }
}

pub fn format_of_odt(format: &str) -> &'static str {
    match format.chars().next().unwrap_or('1') {
        'I' => "ROMAN_CAPITAL",
        'i' => "ROMAN_SMALL",
        'A' => "LATIN_CAPITAL",
        'a' => "LATIN_SMALL",
        '①' => "CIRCLED_DIGIT",
        '가' => "HANGUL_SYLLABLE",
        '㉮' => "CIRCLED_HANGUL_SYLLABLE",
        'ㄱ' => "HANGUL_JAMO",
        '㉠' => "CIRCLED_HANGUL_JAMO",
        '일' => "HANGUL_PHONETIC",
        '一' => "IDEOGRAPH",
        _ => "DIGIT",
    }
}
