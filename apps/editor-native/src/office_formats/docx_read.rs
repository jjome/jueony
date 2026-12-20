//! A Word document (DOCX) read into a [`Flow`].
use std::collections::HashMap;

use roxmltree::Node;

use super::docx_write::format_of_word;
use super::flow::*;
use super::hwpx_read::{LOST_BOXES, LOST_EQUATIONS, LOST_OLE, LOST_SHAPES, push_text, readable_bullet};
use super::package::{Package, XmlNode, parse_xml};

#[derive(Clone, Default)]
struct Look {
    letters: TextLook,
    paragraph: ParagraphLook,
    outline: Option<u8>,
    /// The numbering's id and level.
    number: Option<(String, u8)>,
}

#[derive(Default)]
struct Style<'a, 'input> {
    name: String,
    based_on: Option<String>,
    node: Option<Node<'a, 'input>>,
}

#[derive(Default)]
struct Themes {
    major: [String; 2],
    minor: [String; 2],
}

struct Reader<'a, 'input> {
    package: Package,
    flow: Flow,
    styles: HashMap<String, Style<'a, 'input>>,
    defaults: Look,
    default_style: String,
    themes: Themes,
    /// numId → the list in the flow.
    lists: HashMap<String, usize>,
    counter: ListCounter,
    relations: HashMap<String, (String, bool)>,
    pictures: HashMap<String, Option<usize>>,
    notes: [HashMap<String, (String, HashMap<String, (String, bool)>)>; 2],
    comments: HashMap<String, Comment>,
    /// How many memos were made, and those whose end has not come.
    memos: u32,
    open_memos: HashMap<String, u32>,
    width: i32,
    /// The open complex fields: the instruction so far, whether its result has begun, whether it is a link.
    fields: Vec<(String, bool, bool)>,
    depth: usize,
}

#[derive(Clone)]
struct Comment {
    author: String,
    date: String,
    /// Kept as text, read where its mark stands.
    inside: String,
    relations: HashMap<String, (String, bool)>,
}

const WHOLE: i32 = 9638;

pub fn read(bytes: &[u8]) -> Option<Flow> {
    let mut package = Package::open(bytes)?;
    let root = package.text("_rels/.rels").and_then(|text| {
        let document = parse_xml(&text)?;
        document.descendants().find(|node| node.called("Relationship") && node.attr("Type").is_some_and(|kind| kind.ends_with("/officeDocument")))
            .and_then(|node| node.attr("Target")).map(|path| path.trim_start_matches('/').to_owned())
    }).unwrap_or_else(|| "word/document.xml".into());
    let text = package.text(&root)?;
    let document = parse_xml(&text)?;
    let body = document.root().find("body")?;
    let relations = relations(&mut package, &root);
    let part = |package: &mut Package, kind: &str| {
        relations_of(&relations, kind).and_then(|path| package.text(&path)).unwrap_or_default()
    };
    let styles_text = part(&mut package, "styles");
    let numbering_text = part(&mut package, "numbering");
    let theme_text = part(&mut package, "theme");
    let styles = parse_xml(&styles_text);
    let title = package.text("docProps/core.xml").and_then(|text| {
        parse_xml(&text)?.root().find("title")?.text().map(|title| title.trim().to_owned())
    }).unwrap_or_default();
    let mut notes: [HashMap<_, _>; 2] = Default::default();
    for (index, kind) in ["footnotes", "endnotes"].into_iter().enumerate() {
        let Some(path) = relations_of(&relations, kind) else { continue };
        let Some(text) = package.text(&path) else { continue };
        let named = self::relations(&mut package, &path);
        if let Some(document) = parse_xml(&text) {
            for note in document.root_element().children().filter(|node| node.called("footnote") || node.called("endnote")) {
                if let (Some(id), None) = (note.attr("id"), note.attr("type")) {
                    // Kept as text: each note is read where its mark stands.
                    let inside = format!("<part{}>{}</part>", names(&document), &text[note.range()]);
                    notes[index].insert(id.to_owned(), (inside, named.clone()));
                }
            }
        }
    }
    let mut comments = HashMap::new();
    if let Some(path) = relations_of(&relations, "comments")
        && let Some(text) = package.text(&path)
        && let Some(document) = parse_xml(&text)
    {
        let named = self::relations(&mut package, &path);
        for comment in document.root_element().each("comment") {
            let said = |name: &str| comment.attr(name).unwrap_or_default().trim().to_owned();
            comments.insert(said("id"), Comment {
                author: said("author"), date: said("date"), inside: format!("<part{}>{}</part>", names(&document), &text[comment.range()]), relations: named.clone(),
            });
        }
    }
    let mut reader = Reader {
        package, flow: Flow { title, ..Flow::default() }, styles: HashMap::new(),
        defaults: Look {
            letters: TextLook { font: "맑은 고딕".into(), latin_font: "맑은 고딕".into(), ..TextLook::default() },
            paragraph: ParagraphLook { align: Align::Left, line: LineSpacing::Percent(120), ..ParagraphLook::default() }, ..Look::default()
        },
        default_style: String::new(), themes: themes(&theme_text), lists: HashMap::new(), counter: ListCounter::default(), relations,
        pictures: HashMap::new(), notes, comments, memos: 0, open_memos: HashMap::new(), width: PageSetup::default().text_width(), fields: Vec::new(), depth: 0,
    };
    if let Some(styles) = &styles {
        reader.style_sheet(styles.root_element());
    }
    if let Some(numbering) = parse_xml(&numbering_text) {
        reader.numbering(numbering.root_element());
    }

    // A section's setup stands at its end: find each one's before its paragraphs are read.
    let blocks: Vec<Node<'_, '_>> = body.children().filter(Node::is_element).collect();
    let mut start = 0;
    for (index, node) in blocks.iter().enumerate() {
        let setup = if node.called("sectPr") { Some(*node) } else { node.child("pPr").and_then(|properties| properties.child("sectPr")) };
        if setup.is_none() && index + 1 < blocks.len() {
            continue;
        }
        let mut section = setup.map_or_else(FlowSection::default, |setup| reader.section(setup));
        reader.width = section.page.column_width();
        let continuous = setup.and_then(|setup| setup.child("type")).and_then(|kind| kind.attr("val")) == Some("continuous");
        for node in &blocks[start..=index] {
            reader.block(*node, &mut section.blocks);
        }
        start = index + 1;
        // An empty paragraph that only held the section's end shows nothing.
        if setup.is_some() && !node.called("sectPr") && matches!(section.blocks.last(), Some(Block::Paragraph(last)) if last.is_empty()) && section.blocks.len() > 1 {
            section.blocks.pop();
        }
        let same = reader.flow.sections.last().is_some_and(|last| PageSetup { columns: 1, column_gap: 0, ..last.page.clone() }
            == PageSetup { columns: 1, column_gap: 0, ..section.page.clone() } && last.page.columns == section.page.columns);
        if let (true, true, Some(last)) = (continuous, same, reader.flow.sections.last_mut()) {
            last.blocks.append(&mut section.blocks);
        } else {
            if let Some(last) = reader.flow.sections.last() {
                // A section without its own header goes on with the one before it.
                if section.headers.is_empty() { section.headers.clone_from(&last.headers); }
                if section.footers.is_empty() { section.footers.clone_from(&last.footers); }
            }
            reader.flow.sections.push(section);
        }
    }
    Some(reader.flow)
}

fn names(document: &roxmltree::Document<'_>) -> String {
    document.root_element().namespaces().map(|space| match space.name() {
        Some(name) => format!(" xmlns:{name}=\"{}\"", escape(space.uri())),
        None => format!(" xmlns=\"{}\"", escape(space.uri())),
    }).collect()
}

/// The parts `path` names: id → target and whether it is outside the package. A part's kind is
/// kept under "kind:…".
fn relations(package: &mut Package, path: &str) -> HashMap<String, (String, bool)> {
    let (folder, name) = path.rsplit_once('/').map_or(("", path), |(folder, name)| (folder, name));
    let file = if folder.is_empty() { format!("_rels/{name}.rels") } else { format!("{folder}/_rels/{name}.rels") };
    let mut found = HashMap::new();
    let Some(text) = package.text(&file) else { return found };
    let Some(document) = parse_xml(&text) else { return found };
    for node in document.descendants().filter(|node| node.called("Relationship")) {
        let (Some(id), Some(target)) = (node.attr("Id"), node.attr("Target")) else { continue };
        let outside = node.attr("TargetMode") == Some("External");
        let target = if outside { target.to_owned() } else { joined(folder, target) };
        if let Some(kind) = node.attr("Type").and_then(|kind| kind.rsplit('/').next()) {
            found.entry(format!("kind:{kind}")).or_insert_with(|| (target.clone(), outside));
        }
        found.insert(id.to_owned(), (target, outside));
    }
    found
}

fn relations_of(relations: &HashMap<String, (String, bool)>, kind: &str) -> Option<String> {
    relations.get(&format!("kind:{kind}")).map(|(path, _)| path.clone())
}

pub fn joined(folder: &str, target: &str) -> String {
    if let Some(path) = target.strip_prefix('/') {
        return path.to_owned();
    }
    let mut parts: Vec<&str> = folder.split('/').filter(|part| !part.is_empty()).collect();
    for part in target.split('/') {
        match part {
            "." | "" => {}
            ".." => { parts.pop(); }
            part => parts.push(part),
        }
    }
    parts.join("/")
}

fn themes(text: &str) -> Themes {
    let mut themes = Themes::default();
    let Some(document) = parse_xml(text) else { return themes };
    for (name, fonts) in [("majorFont", &mut themes.major), ("minorFont", &mut themes.minor)] {
        let Some(node) = document.root().find(name) else { continue };
        let face = |name: &str| node.child(name).and_then(|font| font.attr("typeface")).unwrap_or_default().to_owned();
        let korean = node.each("font").into_iter().find(|font| font.attr("script") == Some("Hang")).and_then(|font| font.attr("typeface"));
        fonts[0] = face("latin");
        fonts[1] = Some(face("ea")).filter(|name| !name.is_empty()).or(korean.map(str::to_owned)).unwrap_or_default();
    }
    themes
}

/// Twentieths of a point in HWPUNIT.
fn twips(node: Node<'_, '_>, name: &str) -> Option<i32> {
    node.number(name).map(|value| value.saturating_mul(5))
}

fn switched(node: Node<'_, '_>, name: &str) -> Option<bool> {
    node.child(name).map(|child| !matches!(child.attr("val"), Some("0" | "false" | "off" | "none")))
}

fn edge(node: Node<'_, '_>) -> Edge {
    let kind = match node.attr("val").unwrap_or("nil") {
        "nil" | "none" => return Edge::default(),
        "dashed" | "dashSmallGap" | "dotDash" | "dotDotDash" => EdgeKind::Dash,
        "dotted" => EdgeKind::Dot,
        "double" | "triple" | "thinThickSmallGap" | "thickThinSmallGap" | "doubleWave" => EdgeKind::Double,
        _ => EdgeKind::Solid,
    };
    let width = (f64::from(node.number("sz").unwrap_or(4)) / 8.0 * 25.4 / 72.0 * 100.0).round() as i32;
    Edge { kind, width: width.max(10), color: node.attr("color").and_then(parse_hex_color).unwrap_or(0) }
}

fn fill(node: Node<'_, '_>) -> Option<Option<u32>> {
    node.child("shd").map(|shade| shade.attr("fill").filter(|fill| *fill != "auto").and_then(parse_hex_color))
}

fn highlight(name: &str) -> Option<u32> {
    Some(match name {
        "yellow" => 0xFF_FF00, "green" => 0x00_FF00, "cyan" => 0x00_FFFF, "magenta" => 0xFF_00FF, "blue" => 0x00_00FF, "red" => 0xFF_0000,
        "darkBlue" => 0x00_0080, "darkCyan" => 0x00_8080, "darkGreen" => 0x00_8000, "darkMagenta" => 0x80_0080, "darkRed" => 0x80_0000,
        "darkYellow" => 0x80_8000, "darkGray" => 0x80_8080, "lightGray" => 0xC0_C0C0, "black" => 0, "white" => 0xFF_FFFF, _ => return None,
    })
}

impl<'a, 'input: 'a> Reader<'a, 'input> {
    fn style_sheet(&mut self, root: Node<'a, 'input>) {
        if let Some(defaults) = root.child("docDefaults") {
            let mut look = self.defaults.clone();
            if let Some(properties) = defaults.child("rPrDefault").and_then(|node| node.child("rPr")) {
                self.letters(properties, &mut look.letters);
            }
            if let Some(properties) = defaults.child("pPrDefault").and_then(|node| node.child("pPr")) {
                paragraph_properties(properties, &mut look);
            }
            self.defaults = look;
        }
        for node in root.each("style") {
            let Some(id) = node.attr("styleId") else { continue };
            if node.attr("type") == Some("paragraph") && node.attr("default") == Some("1") {
                self.default_style = id.to_owned();
            }
            self.styles.insert(id.to_owned(), Style {
                name: node.child("name").and_then(|name| name.attr("val")).unwrap_or_default().to_owned(),
                based_on: node.child("basedOn").and_then(|base| base.attr("val")).map(str::to_owned), node: Some(node),
            });
        }
    }

    /// Lays style `id`, and those it is based on, over `look`.
    fn apply_style(&self, id: &str, look: &mut Look) {
        let mut chain = Vec::new();
        let mut next = Some(id.to_owned());
        while let Some(style) = next.as_deref().and_then(|id| self.styles.get(id)) {
            if chain.len() > 20 {
                break;
            }
            chain.extend(style.node);
            next.clone_from(&style.based_on);
        }
        for node in chain.into_iter().rev() {
            if let Some(properties) = node.child("pPr") {
                paragraph_properties(properties, look);
            }
            if let Some(properties) = node.child("rPr") {
                self.letters(properties, &mut look.letters);
            }
        }
    }

    fn letters(&self, node: Node<'_, '_>, look: &mut TextLook) {
        if let Some(fonts) = node.child("rFonts") {
            let themed = |name: &str, hangul: usize| fonts.attr(name).map(|theme| {
                if theme.starts_with("major") { self.themes.major[hangul].clone() } else { self.themes.minor[hangul].clone() }
            }).filter(|name| !name.is_empty());
            if let Some(font) = themed("asciiTheme", 0).or_else(|| fonts.attr("ascii").or(fonts.attr("hAnsi")).map(str::to_owned)) {
                look.latin_font = font;
            }
            if let Some(font) = themed("eastAsiaTheme", 1).or_else(|| fonts.attr("eastAsia").map(str::to_owned)) {
                look.font = font;
            }
        }
        for (name, place) in [
            ("b", &mut look.bold), ("i", &mut look.italic), ("strike", &mut look.strike), ("outline", &mut look.outline), ("shadow", &mut look.shadow),
            ("emboss", &mut look.emboss), ("imprint", &mut look.engrave),
        ] {
            if let Some(on) = switched(node, name) {
                *place = on;
            }
        }
        if let Some(on) = switched(node, "dstrike") {
            look.strike |= on;
        }
        if let Some(size) = node.child("sz").and_then(|size| size.attr("val")?.parse::<f64>().ok()) {
            look.size = (size * 50.0).round().clamp(100.0, 163_800.0) as i32;
        }
        if let Some(color) = node.child("color").and_then(|color| color.attr("val")) {
            look.color = parse_hex_color(color).unwrap_or(0);
        }
        if let Some(gap) = node.child("spacing").and_then(|gap| twips(gap, "val")) {
            look.spacing = (gap * 100 / look.size.max(1)).clamp(-50, 50);
        }
        if let Some(ratio) = node.child("w").and_then(|ratio| ratio.number("val")) {
            look.ratio = ratio.clamp(50, 200);
        }
        if let Some(height) = node.child("position").and_then(|height| height.number("val")) {
            look.offset = (-height * 50 * 100 / look.size.max(1)).clamp(-100, 100);
        }
        if let Some(line) = node.child("u") {
            look.underline = match line.attr("val").unwrap_or("single") {
                "none" => Underline::None,
                "double" | "wavyDouble" => Underline::Double,
                "dotted" | "dottedHeavy" => Underline::Dotted,
                "dash" | "dashLong" | "dashedHeavy" | "dotDash" | "dotDotDash" => Underline::Dashed,
                "wave" | "wavyHeavy" => Underline::Wave,
                _ => Underline::Single,
            };
            look.underline_color = line.attr("color").and_then(parse_hex_color);
        }
        if let Some(fill) = fill(node) {
            look.shade = fill;
        }
        if let Some(color) = node.child("highlight").and_then(|mark| mark.attr("val")) {
            look.shade = highlight(color);
        }
        if let Some(place) = node.child("vertAlign").and_then(|place| place.attr("val")) {
            look.superscript = place == "superscript";
            look.subscript = place == "subscript";
        }
    }

    fn numbering(&mut self, root: Node<'_, '_>) {
        let mut definitions: HashMap<String, ListDefinition> = HashMap::new();
        for node in root.each("abstractNum") {
            let Some(id) = node.attr("abstractNumId") else { continue };
            let mut list = ListDefinition::default();
            for level in node.each("lvl") {
                list.levels.push(list_level(level));
            }
            definitions.insert(id.to_owned(), list);
        }
        for node in root.each("num") {
            let (Some(id), Some(base)) = (node.attr("numId"), node.child("abstractNumId").and_then(|base| base.attr("val"))) else { continue };
            let Some(mut list) = definitions.get(base).cloned() else { continue };
            let mut own = false;
            for change in node.each("lvlOverride") {
                let place = change.number("ilvl").unwrap_or(0).max(0) as usize;
                let Some(level) = list.levels.get_mut(place) else { continue };
                if let Some(start) = change.child("startOverride").and_then(|start| start.number("val")) {
                    level.start = start.max(0) as u32;
                    own = true;
                }
                if let Some(changed) = change.child("lvl") {
                    *level = list_level(changed);
                    own = true;
                }
            }
            // Numberings made from one definition count on together unless one starts anew.
            let index = if own {
                self.flow.lists.push(list);
                self.flow.lists.len() - 1
            } else {
                self.flow.add_list(list)
            };
            self.lists.insert(id.to_owned(), index);
        }
    }

    fn section(&mut self, node: Node<'_, '_>) -> FlowSection {
        let mut page = PageSetup { left: 7200, right: 7200, top: 7200, bottom: 7200, header: 3540, footer: 3540, ..PageSetup::default() };
        if let Some(size) = node.child("pgSz") {
            page.width = twips(size, "w").unwrap_or(page.width).max(7200);
            page.height = twips(size, "h").unwrap_or(page.height).max(7200);
        }
        if let Some(margin) = node.child("pgMar") {
            let side = |name: &str, usual: i32| twips(margin, name).unwrap_or(usual).abs();
            page.left = side("left", 7200) + side("gutter", 0);
            page.right = side("right", 7200);
            page.top = side("top", 7200);
            page.bottom = side("bottom", 7200);
            page.header = side("header", 3540).min(page.top);
            page.footer = side("footer", 3540).min(page.bottom);
        }
        if let Some(columns) = node.child("cols") {
            let own = columns.each("col");
            page.columns = columns.number("num").unwrap_or(own.len().max(1) as i32).clamp(1, 45) as u16;
            page.column_gap = twips(columns, "space").or_else(|| own.first().and_then(|column| twips(*column, "space"))).unwrap_or(3600);
            if page.columns == 1 {
                page.column_gap = 0;
            }
        }
        self.width = page.text_width();
        let mut section = FlowSection {
            first_page_number: node.child("pgNumType").and_then(|number| number.number("start")).map(|number| number.max(1) as u32), page, ..FlowSection::default()
        };
        for reference in node.children().filter(|node| node.called("headerReference") || node.called("footerReference")) {
            let kind = match reference.attr("type") {
                Some("even") => PageKind::Even,
                Some("first") => continue,
                _ => PageKind::Both,
            };
            let Some((path, _)) = reference.attr("id").and_then(|id| self.relations.get(id)).cloned() else { continue };
            let Some(text) = self.package.text(&path) else { continue };
            let named = relations(&mut self.package, &path);
            let blocks = self.part(&text, named);
            let list = if reference.called("headerReference") { &mut section.headers } else { &mut section.footers };
            list.push((kind, blocks));
        }
        for list in [&mut section.headers, &mut section.footers] {
            // With an even page's own one the usual one is the odd pages'.
            if list.iter().any(|(kind, _)| *kind == PageKind::Even) {
                for (kind, _) in list.iter_mut().filter(|(kind, _)| *kind == PageKind::Both) {
                    *kind = PageKind::Odd;
                }
            }
        }
        section
    }

    /// The blocks of a part of its own: a header, footer or note.
    fn part(&mut self, text: &str, named: HashMap<String, (String, bool)>) -> Vec<Block> {
        let outside = std::mem::replace(&mut self.relations, named);
        let pictures = std::mem::take(&mut self.pictures);
        let fields = std::mem::take(&mut self.fields);
        let mut blocks = Vec::new();
        if let Some(document) = parse_xml(text) {
            for node in document.root_element().children().filter(Node::is_element) {
                self.block(node, &mut blocks);
            }
        }
        (self.relations, self.pictures, self.fields) = (outside, pictures, fields);
        blocks
    }

    fn block(&mut self, node: Node<'_, '_>, blocks: &mut Vec<Block>) {
        if self.depth > 60 {
            return;
        }
        self.depth += 1;
        match node.tag_name().name() {
            "p" => self.paragraph(node, blocks),
            "tbl" => {
                let table = self.table(node);
                blocks.push(Block::Table(table));
            }
            "sdt" => {
                for child in node.child("sdtContent").into_iter().flat_map(|content| content.children()).filter(Node::is_element) {
                    self.block(child, blocks);
                }
            }
            "customXml" | "ins" | "moveTo" | "footnote" | "endnote" | "comment" => {
                for child in node.children().filter(Node::is_element) {
                    self.block(child, blocks);
                }
            }
            _ => {}
        }
        self.depth -= 1;
    }

    fn paragraph(&mut self, node: Node<'_, '_>, blocks: &mut Vec<Block>) {
        let properties = node.child("pPr");
        let style = properties.and_then(|node| node.child("pStyle")).and_then(|style| style.attr("val")).map_or_else(|| self.default_style.clone(), str::to_owned);
        let mut look = self.defaults.clone();
        self.apply_style(&style, &mut look);
        let name = self.styles.get(&style).filter(|_| style != self.default_style).map(|style| style.name.clone()).unwrap_or_default();
        if let Some(level) = name.to_ascii_lowercase().strip_prefix("heading ").and_then(|level| level.parse::<u8>().ok()) {
            look.outline = look.outline.or(Some(level.clamp(1, 9) - 1));
        }
        // A list's own indents come before the paragraph's.
        if let Some(properties) = properties {
            paragraph_properties(properties, &mut look);
        }
        let mut mark = look.letters.clone();
        if let Some(letters) = properties.and_then(|node| node.child("rPr")) {
            self.letters(letters, &mut mark);
        }
        let mut paragraph = FlowParagraph {
            style: hanging(look.paragraph.clone()), style_name: name, outline: look.outline, look: mark, ..FlowParagraph::default()
        };
        if let Some((id, level)) = look.number.as_ref().filter(|(id, _)| id != "0")
            && let Some(index) = self.lists.get(id).copied()
        {
            let (marker, number) = self.counter.next(index, &self.flow.lists[index], *level);
            if !marker.trim().is_empty() {
                paragraph.list = Some(ListMark { list: index, level: *level, marker, number });
            }
        }
        let mut boxes = Vec::new();
        self.runs(node, &look.letters, &mut paragraph, &mut boxes, blocks);
        blocks.push(Block::Paragraph(paragraph));
        blocks.append(&mut boxes);
    }

    /// The runs of a paragraph, hyperlink or inserted change. Text boxes go to `boxes`.
    fn runs(&mut self, node: Node<'_, '_>, look: &TextLook, paragraph: &mut FlowParagraph, boxes: &mut Vec<Block>, blocks: &mut Vec<Block>) {
        for child in node.children().filter(Node::is_element) {
            match child.tag_name().name() {
                "r" => {
                    let mut own = look.clone();
                    if let Some(properties) = child.child("rPr") {
                        if let Some(id) = properties.child("rStyle").and_then(|style| style.attr("val")) {
                            let mut styled = Look { letters: own, ..Look::default() };
                            self.apply_style(id, &mut styled);
                            own = styled.letters;
                        }
                        self.letters(properties, &mut own);
                        if switched(properties, "vanish") == Some(true) {
                            continue;
                        }
                    }
                    for part in child.children().filter(Node::is_element) {
                        self.run_part(part, &own, paragraph, boxes, blocks);
                    }
                }
                "hyperlink" => {
                    let target = child.attr("id").and_then(|id| self.relations.get(id)).map(|(target, _)| target.clone())
                        .or_else(|| child.attr("anchor").map(|name| format!("#{name}")));
                    if let Some(target) = &target {
                        paragraph.inlines.push(Inline::LinkStart(target.clone()));
                    }
                    self.runs(child, look, paragraph, boxes, blocks);
                    if target.is_some() {
                        paragraph.inlines.push(Inline::LinkEnd);
                    }
                }
                "fldSimple" => {
                    let instruction = child.attr("instr").unwrap_or_default().to_owned();
                    match field_kind(&instruction) {
                        Field::Page => paragraph.inlines.push(Inline::PageNumber(look.clone())),
                        Field::Pages => paragraph.inlines.push(Inline::PageCount(look.clone())),
                        Field::Link(target) => {
                            paragraph.inlines.push(Inline::LinkStart(target));
                            self.runs(child, look, paragraph, boxes, blocks);
                            paragraph.inlines.push(Inline::LinkEnd);
                        }
                        Field::Other => self.runs(child, look, paragraph, boxes, blocks),
                    }
                }
                "ins" | "moveTo" | "smartTag" | "customXml" | "dir" | "bdo" => self.runs(child, look, paragraph, boxes, blocks),
                "sdt" => {
                    if let Some(content) = child.child("sdtContent") {
                        self.runs(content, look, paragraph, boxes, blocks);
                    }
                }
                "bookmarkStart" => {
                    if let Some(name) = child.attr("name").filter(|name| *name != "_GoBack") {
                        paragraph.inlines.push(Inline::Bookmark(name.to_owned()));
                    }
                }
                "commentRangeStart" => self.start_memo(child.attr("id").unwrap_or_default(), paragraph),
                "commentRangeEnd" => {
                    if let Some(id) = child.attr("id").and_then(|id| self.open_memos.get(id)) {
                        paragraph.inlines.push(Inline::MemoEnd(*id));
                    }
                }
                "oMath" | "oMathPara" => {
                    self.flow.losses.insert(LOST_EQUATIONS);
                    let text: String = child.descendants().filter(|node| node.called("t")).filter_map(|node| node.text()).collect();
                    push_text(&mut paragraph.inlines, &text, TextLook { italic: true, ..look.clone() });
                }
                _ => {}
            }
        }
    }

    fn start_memo(&mut self, id: &str, paragraph: &mut FlowParagraph) {
        let Some(comment) = self.comments.get(id).cloned() else { return };
        let blocks = self.part(&comment.inside, comment.relations);
        self.memos += 1;
        self.open_memos.insert(id.to_owned(), self.memos);
        paragraph.inlines.push(Inline::MemoStart(FlowMemo { id: self.memos, author: comment.author, date: comment.date, blocks }));
    }

    fn run_part(&mut self, node: Node<'_, '_>, look: &TextLook, paragraph: &mut FlowParagraph, boxes: &mut Vec<Block>, blocks: &mut Vec<Block>) {
        let name = node.tag_name().name();
        // What stands before a field's result is its instruction, not text.
        if self.fields.iter().any(|(_, shown, _)| !shown) && !matches!(name, "fldChar" | "instrText") {
            return;
        }
        let hidden = self.fields.iter().any(|(instruction, _, _)| matches!(field_kind(instruction), Field::Page | Field::Pages));
        if hidden && matches!(name, "t" | "tab") {
            return;
        }
        match name {
            "t" => push_text(&mut paragraph.inlines, node.text().unwrap_or_default(), look.clone()),
            "tab" => paragraph.inlines.push(Inline::Tab(look.clone())),
            "ptab" => paragraph.inlines.push(Inline::Tab(look.clone())),
            "noBreakHyphen" => push_text(&mut paragraph.inlines, "\u{2011}", look.clone()),
            "softHyphen" => push_text(&mut paragraph.inlines, "\u{AD}", look.clone()),
            "cr" => paragraph.inlines.push(Inline::LineBreak(look.clone())),
            "sym" => {
                let letter = node.attr("char").and_then(|code| u32::from_str_radix(code, 16).ok()).and_then(char::from_u32);
                if let Some(letter) = letter {
                    push_text(&mut paragraph.inlines, &readable_bullet(letter).to_string(), look.clone());
                }
            }
            "br" => match node.attr("type") {
                Some(kind @ ("page" | "column")) => {
                    // What follows the break is a paragraph of its own on the next page.
                    let rest = FlowParagraph {
                        inlines: Vec::new(), list: None, outline: None, page_break: kind == "page", column_break: kind == "column", ..paragraph.clone()
                    };
                    let before = std::mem::replace(paragraph, rest);
                    if !before.is_empty() || before.page_break {
                        blocks.push(Block::Paragraph(before));
                    }
                }
                _ => paragraph.inlines.push(Inline::LineBreak(look.clone())),
            },
            "fldChar" => match node.attr("fldCharType") {
                Some("begin") => self.fields.push((String::new(), false, false)),
                Some("separate") => {
                    if let Some((instruction, shown, linked)) = self.fields.last_mut() {
                        *shown = true;
                        if let Field::Link(target) = field_kind(instruction) {
                            *linked = true;
                            paragraph.inlines.push(Inline::LinkStart(target));
                        }
                    }
                }
                _ => {
                    if let Some((instruction, _, linked)) = self.fields.pop() {
                        match field_kind(&instruction) {
                            Field::Page => paragraph.inlines.push(Inline::PageNumber(look.clone())),
                            Field::Pages => paragraph.inlines.push(Inline::PageCount(look.clone())),
                            _ if linked => paragraph.inlines.push(Inline::LinkEnd),
                            _ => {}
                        }
                    }
                }
            },
            "instrText" => {
                if let Some((instruction, _, _)) = self.fields.last_mut() {
                    instruction.push_str(node.text().unwrap_or_default());
                }
            }
            "footnoteReference" | "endnoteReference" => {
                let end = name == "endnoteReference";
                if let Some((text, named)) = node.attr("id").and_then(|id| self.notes[usize::from(end)].get(id)).cloned() {
                    let blocks = self.part(&text, named);
                    let plain = TextLook { superscript: false, ..look.clone() };
                    paragraph.inlines.push(Inline::Note { end, blocks, look: plain });
                }
            }
            "commentReference" => {
                // A comment on no text has only this mark.
                let id = node.attr("id").unwrap_or_default();
                if !self.open_memos.contains_key(id) {
                    self.start_memo(id, paragraph);
                    if let Some(id) = self.open_memos.get(id) {
                        paragraph.inlines.push(Inline::MemoEnd(*id));
                    }
                }
            }
            "drawing" => self.drawing(node, paragraph, boxes),
            "pict" | "object" => self.old_picture(node, paragraph, boxes),
            "AlternateContent" => {
                let chosen = node.child("Choice").filter(|choice| choice.find("drawing").is_some()).or_else(|| node.child("Fallback"));
                for part in chosen.into_iter().flat_map(|choice| choice.children()).filter(Node::is_element) {
                    self.run_part(part, look, paragraph, boxes, blocks);
                }
            }
            _ => {}
        }
    }

    fn image(&mut self, id: &str) -> Option<usize> {
        if let Some(known) = self.pictures.get(id) {
            return *known;
        }
        let (path, outside) = self.relations.get(id)?.clone();
        let data = if outside { None } else { self.package.read(&path) };
        let image = data.filter(|data| !data.is_empty()).map(|data| {
            let extension = image_extension(&data).map_or_else(|| path.rsplit('.').next().unwrap_or("bin").to_ascii_lowercase(), str::to_owned);
            self.flow.add_image(data, &extension)
        });
        self.pictures.insert(id.to_owned(), image);
        image
    }

    fn drawing(&mut self, node: Node<'_, '_>, paragraph: &mut FlowParagraph, boxes: &mut Vec<Block>) {
        let Some(frame) = node.children().find(|child| child.called("inline") || child.called("anchor")) else { return };
        let emu = |node: Option<Node<'_, '_>>, name: &str| node.and_then(|node| node.attr(name)?.parse::<f64>().ok()).map(|value| (value / 127.0).round() as i32);
        let extent = frame.child("extent");
        let (width, height) = (emu(extent, "cx").unwrap_or(7200).max(1), emu(extent, "cy").unwrap_or(7200).max(1));
        for text in frame.descendants().filter(|node| node.called("txbxContent")) {
            self.text_box(text, width, boxes);
        }
        let pictures: Vec<Node<'_, '_>> = frame.descendants().filter(|node| node.called("pic")).collect();
        if pictures.is_empty() {
            if frame.find("chart").is_some() || frame.find("relIds").is_some() {
                self.flow.losses.insert(LOST_OLE);
            } else if frame.find("txbxContent").is_none() {
                self.flow.losses.insert(LOST_SHAPES);
            }
            return;
        }
        let place = frame.called("anchor").then(|| {
            let offset = |name: &str| frame.child(name).map(|position| {
                let from = position.attr("relativeFrom").unwrap_or_default().to_owned();
                let align = position.child("align").and_then(|align| align.text()).unwrap_or_default().to_owned();
                let value = position.child("posOffset").and_then(|value| value.text()?.trim().parse::<f64>().ok()).map_or(0, |value| (value / 127.0) as i32);
                (from, align, value)
            }).unwrap_or_default();
            let (across, side, x) = offset("positionH");
            let (down, _, y) = offset("positionV");
            let from_paper = across == "page" && down == "page";
            let x = match side.as_str() { "center" => (self.width - width) / 2, "right" => self.width - width, _ => x };
            let wrap = if frame.child("wrapTopAndBottom").is_some() { Wrap::TopAndBottom }
                else if frame.child("wrapNone").is_none() { Wrap::Square }
                else if frame.attr("behindDoc") == Some("1") { Wrap::Behind } else { Wrap::InFront };
            PicturePlace { x: x.max(0), y: if from_paper || down == "paragraph" { y.max(0) } else { 0 }, from_paper, wrap }
        });
        let alone = pictures.len() == 1;
        for picture in pictures {
            let Some(blip) = picture.find("blip") else { continue };
            let Some(image) = blip.attr("embed").and_then(|id| self.image(id)) else { continue };
            let size = picture.child("spPr").and_then(|shape| shape.find("ext"));
            let (width, height) = if alone { (width, height) } else { (emu(size, "cx").unwrap_or(width), emu(size, "cy").unwrap_or(height)) };
            let crop = picture.find("srcRect").map_or([0; 4], |cut| ["l", "r", "t", "b"].map(|side| (cut.number(side).unwrap_or(0) / 100).clamp(0, 999)));
            let named = frame.child("docPr");
            let link = frame.descendants().find(|node| node.called("hlinkClick")).and_then(|node| node.attr("id"))
                .and_then(|id| self.relations.get(id)).filter(|(_, outside)| *outside).map(|(target, _)| target.clone());
            paragraph.inlines.push(Inline::Picture(FlowPicture {
                image, width: width.max(1), height: height.max(1), description: named.and_then(|node| node.attr("descr")).unwrap_or_default().to_owned(),
                link, place, crop: if crop[0] + crop[1] < 1000 && crop[2] + crop[3] < 1000 { crop } else { [0; 4] },
            }));
        }
    }

    /// A picture or text box in Word's older drawing language.
    fn old_picture(&mut self, node: Node<'_, '_>, paragraph: &mut FlowParagraph, boxes: &mut Vec<Block>) {
        let shape = node.descendants().find(|node| matches!(node.tag_name().name(), "shape" | "rect"));
        let size = |name: &str| shape.and_then(|shape| shape.attr("style")).and_then(|style| {
            style.split(';').find_map(|part| part.split_once(':').filter(|(key, _)| key.trim() == name).and_then(|(_, value)| super::html_read::length(value, 1000, 0)))
        }).filter(|size| *size > 0);
        let width = size("width").unwrap_or(14_400);
        let mut held = false;
        for text in node.descendants().filter(|node| node.called("txbxContent")) {
            held = true;
            self.text_box(text, width, boxes);
        }
        if let Some(image) = node.find("imagedata").and_then(|data| data.attr("id")).and_then(|id| self.image(id)) {
            held = true;
            let natural = natural_size(image_size(&self.flow.images[image].data).unwrap_or((200, 200)), self.width);
            paragraph.inlines.push(Inline::Picture(FlowPicture {
                image, width: size("width").unwrap_or(natural.0), height: size("height").unwrap_or(natural.1), ..FlowPicture::default()
            }));
        }
        if node.called("object") {
            self.flow.losses.insert(LOST_OLE);
        } else if !held {
            self.flow.losses.insert(LOST_SHAPES);
        }
    }

    fn text_box(&mut self, node: Node<'_, '_>, width: i32, boxes: &mut Vec<Block>) {
        self.flow.losses.insert(LOST_BOXES);
        let mut blocks = Vec::new();
        for child in node.children().filter(Node::is_element) {
            self.block(child, &mut blocks);
        }
        let cell = FlowCell { row_span: 1, column_span: 1, borders: [Edge::solid(12, 0); 4], margins: [510, 510, 283, 283], blocks, ..FlowCell::default() };
        boxes.push(Block::Table(FlowTable { columns: vec![width.clamp(1417, self.width.max(1417))], rows: 1, cells: vec![cell], align: Align::Left, ..FlowTable::default() }));
    }

    fn table(&mut self, node: Node<'_, '_>) -> FlowTable {
        let outer = self.width;
        let mut table = FlowTable { page_break: true, align: Align::Left, ..FlowTable::default() };
        // left, right, top, bottom, then the lines between cells: up and down, and across.
        let mut lines = [Edge::default(); 6];
        let mut margins = [540, 540, 0, 0];
        let mut base_fill = None;
        let properties = node.child("tblPr");
        let mut chain = Vec::new();
        let mut next = properties.and_then(|node| node.child("tblStyle")).and_then(|style| style.attr("val")).map(str::to_owned);
        while let Some(style) = next.as_deref().and_then(|id| self.styles.get(id)) {
            if chain.len() > 20 { break; }
            chain.extend(style.node);
            next.clone_from(&style.based_on);
        }
        let styled: Vec<Node<'_, '_>> = chain.iter().rev().filter_map(|node| node.child("tblPr")).collect();
        let read = |properties: Node<'_, '_>, lines: &mut [Edge; 6], margins: &mut [i32; 4]| {
            if let Some(borders) = properties.child("tblBorders") {
                for (index, names) in [["left", "start"], ["right", "end"], ["top", "top"], ["bottom", "bottom"], ["insideV", "insideV"], ["insideH", "insideH"]].into_iter().enumerate() {
                    if let Some(line) = borders.child(names[0]).or_else(|| borders.child(names[1])) {
                        lines[index] = edge(line);
                    }
                }
            }
            if let Some(sides) = properties.child("tblCellMar") {
                read_margins(sides, margins);
            }
        };
        for properties in styled {
            read(properties, &mut lines, &mut margins);
        }
        let head = chain.iter().rev().flat_map(|node| node.each("tblStylePr")).filter(|part| part.attr("type") == Some("firstRow"))
            .filter_map(|part| Some((part.child("tcPr").and_then(fill).flatten(), switched(part.child("rPr")?, "b") == Some(true)))).last();
        if let Some(properties) = properties {
            read(properties, &mut lines, &mut margins);
            table.align = match properties.child("jc").and_then(|align| align.attr("val")) {
                Some("center") => Align::Center,
                Some("right" | "end") => Align::Right,
                _ => Align::Left,
            };
            base_fill = fill(properties).flatten();
        }
        let grid: Vec<i32> = node.child("tblGrid").map(|grid| grid.each("gridCol").into_iter().map(|column| twips(column, "w").unwrap_or(0)).collect()).unwrap_or_default();
        let mut widths: Vec<(usize, usize, i32)> = Vec::new();
        let rows: Vec<Node<'_, '_>> = node.children().flat_map(|child| match child.tag_name().name() {
            "tr" => vec![child],
            "sdt" => child.child("sdtContent").map(|content| content.each("tr")).unwrap_or_default(),
            "ins" | "customXml" => child.each("tr"),
            _ => Vec::new(),
        }).collect();
        let last_row = rows.len().saturating_sub(1);
        // The cell each column's run of merged cells began with.
        let mut merged: HashMap<u16, usize> = HashMap::new();
        for (row, node) in rows.iter().enumerate().take(5000) {
            let setup = node.child("trPr");
            let height = setup.and_then(|setup| setup.child("trHeight")).and_then(|height| twips(height, "val")).unwrap_or(0).clamp(0, 80_000);
            let header = setup.and_then(|setup| switched(setup, "tblHeader")) == Some(true);
            table.repeat_header |= header;
            let mut column = setup.and_then(|setup| setup.child("gridBefore")).and_then(|before| before.number("val")).unwrap_or(0).clamp(0, 250) as u16;
            let cells: Vec<Node<'_, '_>> = node.children().flat_map(|child| match child.tag_name().name() {
                "tc" => vec![child],
                "sdt" => child.child("sdtContent").map(|content| content.each("tc")).unwrap_or_default(),
                _ => Vec::new(),
            }).collect();
            for node in cells {
                let setup = node.child("tcPr");
                let property = |name: &str| setup.and_then(|setup| setup.child(name));
                let span = property("gridSpan").and_then(|span| span.number("val")).unwrap_or(1).clamp(1, 250) as u16;
                let merge = property("vMerge").map(|merge| merge.attr("val").unwrap_or("continue") == "restart");
                if merge == Some(false) && let Some(index) = merged.get(&column).copied() {
                    let cell = &mut table.cells[index];
                    cell.row_span = (row as u16 + 1).saturating_sub(cell.row).max(1);
                    let bottom = property("tcBorders").and_then(|borders| borders.child("bottom")).map(edge);
                    cell.borders[3] = bottom.unwrap_or(if row == last_row { lines[3] } else { lines[5] });
                    column += span;
                    continue;
                }
                let mut cell = FlowCell {
                    row: row as u16, column, row_span: 1, column_span: span, height, header, margins, fill: setup.and_then(fill).unwrap_or(base_fill), ..FlowCell::default()
                };
                let ends = usize::from(column + span) >= grid.len();
                cell.borders = [
                    if column == 0 { lines[0] } else { lines[4] }, if ends { lines[1] } else { lines[4] },
                    if row == 0 { lines[2] } else { lines[5] }, if row == last_row { lines[3] } else { lines[5] },
                ];
                if let Some(borders) = property("tcBorders") {
                    for (index, names) in [["left", "start"], ["right", "end"], ["top", "top"], ["bottom", "bottom"]].into_iter().enumerate() {
                        if let Some(line) = borders.child(names[0]).or_else(|| borders.child(names[1])) {
                            cell.borders[index] = edge(line);
                        }
                    }
                }
                if let Some(sides) = property("tcMar") {
                    read_margins(sides, &mut cell.margins);
                }
                cell.vertical = match property("vAlign").and_then(|align| align.attr("val")) {
                    Some("center") => CellAlign::Center,
                    Some("bottom") => CellAlign::Bottom,
                    _ => CellAlign::Top,
                };
                let shares = grid.get(usize::from(column)..usize::from(column + span)).map(|part| part.iter().sum::<i32>()).filter(|width| *width > 0);
                let own = property("tcW").filter(|width| width.attr("type") != Some("pct")).and_then(|width| twips(width, "w")).filter(|width| *width > 0);
                let width = own.or(shares).unwrap_or(0);
                widths.push((usize::from(column), usize::from(span), width));
                self.width = (if width > 0 { width } else { outer / 2 } - cell.margins[0] - cell.margins[1]).max(1000);
                for child in node.children().filter(Node::is_element) {
                    self.block(child, &mut cell.blocks);
                }
                if let (0, Some((shade, bold))) = (row, head) {
                    cell.fill = cell.fill.or(shade);
                    if bold {
                        embolden(&mut cell.blocks);
                    }
                }
                trim_cell(&mut cell.blocks);
                if merge == Some(true) { merged.insert(column, table.cells.len()); } else { merged.remove(&column); }
                table.cells.push(cell);
                column += span;
            }
        }
        self.width = outer;
        table.rows = rows.len().min(5000) as u16;
        let columns = table.cells.iter().map(|cell| usize::from(cell.column + cell.column_span)).max().unwrap_or(0);
        table.columns = if grid.len() >= columns && grid.iter().take(columns).all(|width| *width > 0) {
            grid[..columns].to_vec()
        } else {
            super::hwpx_read::solve_columns(columns, &widths)
        };
        // A table wider than the page is drawn in to fit it.
        let sum: i32 = table.columns.iter().sum();
        let room = outer.max(WHOLE);
        if sum > room * 11 / 10 {
            for width in &mut table.columns {
                *width = (i64::from(*width) * i64::from(room) / i64::from(sum)) as i32;
            }
        }
        table
    }
}

/// Word ends a cell in an empty paragraph after a table; it is not shown as a line here.
fn trim_cell(blocks: &mut Vec<Block>) {
    if let [.., Block::Table(_), Block::Paragraph(last)] = blocks.as_slice()
        && last.is_empty()
    {
        blocks.pop();
    }
}

fn embolden(blocks: &mut [Block]) {
    for block in blocks {
        if let Block::Paragraph(paragraph) = block {
            for inline in &mut paragraph.inlines {
                if let Inline::Text(_, look) = inline {
                    look.bold = true;
                }
            }
        }
    }
}

/// Word measures a hanging line from the others; Hangul measures from the hanging one.
pub fn hanging(mut look: ParagraphLook) -> ParagraphLook {
    if look.indent < 0 {
        look.left = (look.left + look.indent).max(0);
    }
    look
}

fn read_margins(node: Node<'_, '_>, margins: &mut [i32; 4]) {
    for (index, names) in [["left", "start"], ["right", "end"], ["top", "top"], ["bottom", "bottom"]].into_iter().enumerate() {
        if let Some(side) = node.child(names[0]).or_else(|| node.child(names[1])) {
            margins[index] = twips(side, "w").unwrap_or(margins[index]).max(0);
        }
    }
}

fn list_level(node: Node<'_, '_>) -> ListLevel {
    let value = |name: &str| node.child(name).and_then(|child| child.attr("val"));
    let text = value("lvlText").unwrap_or_default();
    let start = value("start").and_then(|start| start.parse().ok()).unwrap_or(1);
    match value("numFmt").unwrap_or("decimal") {
        "bullet" => ListLevel::bullet(readable_bullet(text.chars().next().unwrap_or('●'))),
        "none" => ListLevel::number("DIGIT", &text.chars().filter(|letter| *letter != '%' && !letter.is_ascii_digit()).collect::<String>(), start),
        format => ListLevel::number(format_of_word(format), &text.replace('%', "^"), start),
    }
}

fn paragraph_properties(node: Node<'_, '_>, look: &mut Look) {
    let paragraph = &mut look.paragraph;
    for (name, place) in [
        ("keepNext", &mut paragraph.keep_with_next), ("keepLines", &mut paragraph.keep_lines),
        ("pageBreakBefore", &mut paragraph.page_break_before), ("widowControl", &mut paragraph.widow_control),
    ] {
        if let Some(on) = switched(node, name) {
            *place = on;
        }
    }
    if let Some(align) = node.child("jc").and_then(|align| align.attr("val")) {
        paragraph.align = match align {
            "center" => Align::Center,
            "right" | "end" => Align::Right,
            "both" => Align::Justify,
            "distribute" => Align::Distribute,
            _ => Align::Left,
        };
    }
    if let Some(indent) = node.child("ind") {
        // Counted in letters when the file says so, about 10 points each.
        let letters = |name: &str| indent.number(name).map(|hundredths| hundredths * 10);
        if let Some(value) = twips(indent, "left").or_else(|| twips(indent, "start")).or_else(|| letters("leftChars")) {
            paragraph.left = value;
        }
        if let Some(value) = twips(indent, "right").or_else(|| twips(indent, "end")).or_else(|| letters("rightChars")) {
            paragraph.right = value;
        }
        if let Some(value) = twips(indent, "hanging") {
            paragraph.indent = -value;
        } else if let Some(value) = twips(indent, "firstLine").or_else(|| letters("firstLineChars")) {
            paragraph.indent = value;
        }
    }
    if let Some(spacing) = node.child("spacing") {
        if let Some(value) = twips(spacing, "before") {
            paragraph.before = value;
        }
        if let Some(value) = twips(spacing, "after") {
            paragraph.after = value;
        }
        if let Some(value) = spacing.number("line") {
            paragraph.line = match spacing.attr("lineRule") {
                Some("exact") => LineSpacing::Fixed(value * 5),
                Some("atLeast") => LineSpacing::AtLeast(value * 5),
                _ => LineSpacing::Percent((f64::from(value) / 240.0 * 120.0).round() as i32),
            };
        }
    }
    if let Some(borders) = node.child("pBdr") {
        for (index, name) in ["left", "right", "top", "bottom"].into_iter().enumerate() {
            if let Some(line) = borders.child(name) {
                paragraph.borders[index] = edge(line);
            }
        }
    }
    if let Some(fill) = fill(node) {
        paragraph.fill = fill;
    }
    if let Some(tabs) = node.child("tabs") {
        for tab in tabs.each("tab") {
            let Some(position) = twips(tab, "pos") else { continue };
            paragraph.tabs.retain(|stop| stop.position != position);
            let kind = match tab.attr("val") {
                Some("clear") => continue,
                Some("right" | "end") => TabKind::Right,
                Some("center") => TabKind::Center,
                Some("decimal") => TabKind::Decimal,
                _ => TabKind::Left,
            };
            paragraph.tabs.push(TabStop { position, kind, dotted: tab.attr("leader").is_some_and(|leader| leader != "none") });
        }
        paragraph.tabs.sort_by_key(|stop| stop.position);
    }
    if let Some(level) = node.child("outlineLvl").and_then(|level| level.number("val")) {
        look.outline = (0..9).contains(&level).then_some(level as u8);
    }
    if let Some(number) = node.child("numPr") {
        let known = look.number.take();
        let level = number.child("ilvl").and_then(|level| level.number("val")).map(|level| level.clamp(0, 8) as u8);
        let id = number.child("numId").and_then(|id| id.attr("val")).map(str::to_owned);
        look.number = match (id, known) {
            (Some(id), known) => Some((id, level.or(known.map(|(_, level)| level)).unwrap_or(0))),
            (None, Some((id, before))) => Some((id, level.unwrap_or(before))),
            (None, None) => None,
        };
    }
}

pub enum Field {
    Page,
    Pages,
    Link(String),
    Other,
}

/// What a Word field's instruction does.
pub fn field_kind(instruction: &str) -> Field {
    let text = instruction.trim();
    let name = text.split_whitespace().next().unwrap_or_default().to_ascii_uppercase();
    match name.as_str() {
        "PAGE" => Field::Page,
        "NUMPAGES" | "SECTIONPAGES" => Field::Pages,
        "HYPERLINK" => {
            let quoted = |text: &str| text.split('"').nth(1).map(str::to_owned);
            let rest = &text[name.len()..];
            let place = rest.find("\\l").map(|at| (&rest[..at], quoted(&rest[at..])));
            let address = match &place {
                Some((before, _)) => quoted(before),
                None => quoted(rest).or_else(|| rest.split_whitespace().next().map(str::to_owned)),
            }.unwrap_or_default();
            let anchor = place.and_then(|(_, name)| name).map(|name| format!("#{name}")).unwrap_or_default();
            let target = format!("{address}{anchor}");
            if target.is_empty() { Field::Other } else { Field::Link(target) }
        }
        _ => Field::Other,
    }
}
