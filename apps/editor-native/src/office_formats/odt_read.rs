//! An OpenDocument text (ODT) read into a [`Flow`].
use std::collections::HashMap;

use roxmltree::Node;

use super::docx_read::hanging;
use super::flow::*;
use super::html_read::length;
use super::hwpx_read::{LOST_BOXES, LOST_OLE, LOST_SHAPES, push_text, readable_bullet, solve_columns};
use super::odt_write::format_of_odt;
use super::package::{Package, XmlNode, parse_xml};

#[derive(Clone, Default)]
struct Look {
    letters: TextLook,
    paragraph: ParagraphLook,
    page_break: bool,
    column_break: bool,
}

type StyleKey = (String, String);

struct Reader<'a, 'input> {
    package: Package,
    flow: Flow,
    /// family and name → the style, the body's own ones before the document's.
    styles: HashMap<StyleKey, Node<'a, 'input>>,
    lists: HashMap<String, usize>,
    fonts: HashMap<String, String>,
    counter: ListCounter,
    base: Look,
    pictures: HashMap<String, Option<usize>>,
    masters: HashMap<String, Node<'a, 'input>>,
    layouts: HashMap<String, Node<'a, 'input>>,
    width: i32,
    depth: usize,
    /// How many memos were met, and their names.
    memos: u32,
    memo_names: HashMap<String, u32>,
}

pub fn read(bytes: &[u8]) -> Option<Flow> {
    let mut package = Package::open(bytes)?;
    let content_text = package.text("content.xml")?;
    let styles_text = package.text("styles.xml").unwrap_or_default();
    let content = parse_xml(&content_text)?;
    let sheet = parse_xml(&styles_text);
    let body = content.descendants().find(|node| node.called("body"))?.child("text")?;
    let title = package.text("meta.xml").and_then(|text| parse_xml(&text)?.root().find("title")?.text().map(|title| title.trim().to_owned())).unwrap_or_default();
    let mut reader = Reader {
        package, flow: Flow { title, ..Flow::default() }, styles: HashMap::new(), lists: HashMap::new(), fonts: HashMap::new(), counter: ListCounter::default(),
        base: Look {
            letters: TextLook { font: "맑은 고딕".into(), latin_font: "맑은 고딕".into(), size: 1200, ..TextLook::default() },
            paragraph: ParagraphLook { align: Align::Left, line: LineSpacing::Percent(120), ..ParagraphLook::default() }, ..Look::default()
        },
        pictures: HashMap::new(), masters: HashMap::new(), layouts: HashMap::new(), width: PageSetup::default().text_width(), depth: 0,
        memos: 0, memo_names: HashMap::new(),
    };
    for document in sheet.iter().chain([&content]) {
        for node in document.descendants().filter(|node| node.is_element()) {
            let name = || node.attr("name").unwrap_or_default().to_owned();
            match node.tag_name().name() {
                "style" => { reader.styles.insert((node.attr("family").unwrap_or_default().to_owned(), name()), node); }
                "default-style" if node.attr("family") == Some("paragraph") => {
                    let mut base = reader.base.clone();
                    reader.lay(node, &mut base);
                    reader.base = base;
                }
                "font-face" => {
                    let family = node.attr("font-family").unwrap_or_default().split(',').next().unwrap_or_default().trim().trim_matches(['\'', '"']).to_owned();
                    reader.fonts.insert(name(), family);
                }
                "list-style" => {
                    let list = list_definition(node);
                    reader.flow.lists.push(list);
                    reader.lists.insert(name(), reader.flow.lists.len() - 1);
                }
                "master-page" => { reader.masters.insert(name(), node); }
                "page-layout" => { reader.layouts.insert(name(), node); }
                _ => {}
            }
        }
    }
    let mut section = reader.section("Standard");
    reader.body(body, &mut section);
    reader.flow.sections.push(section);
    Some(reader.flow)
}

fn size(node: Node<'_, '_>, name: &str, whole: i32) -> Option<i32> {
    length(node.attr(name)?, 1200, whole)
}

fn edge(text: &str) -> Edge {
    let mut edge = Edge { kind: EdgeKind::None, width: 26, color: 0 };
    for word in text.split_whitespace() {
        match word {
            "none" | "hidden" => return Edge::default(),
            "solid" => edge.kind = EdgeKind::Solid,
            "dashed" => edge.kind = EdgeKind::Dash,
            "dotted" => edge.kind = EdgeKind::Dot,
            "double" => edge.kind = EdgeKind::Double,
            word if word.starts_with('#') => edge.color = parse_hex_color(word).unwrap_or(0),
            word => if let Some(width) = length(word, 1200, 0) {
                edge.width = (f64::from(width) / MM * 100.0).round().max(10.0) as i32;
            },
        }
    }
    edge
}

fn borders(node: Node<'_, '_>, edges: &mut [Edge; 4]) {
    if let Some(all) = node.attr("border") {
        *edges = [edge(all); 4];
    }
    for (index, name) in ["border-left", "border-right", "border-top", "border-bottom"].into_iter().enumerate() {
        if let Some(line) = node.attr(name) {
            edges[index] = edge(line);
        }
    }
}

fn list_definition(node: Node<'_, '_>) -> ListDefinition {
    let mut list = ListDefinition::default();
    for level in node.children().filter(Node::is_element) {
        let place = level.number("level").unwrap_or(list.levels.len() as i32 + 1);
        let read = if level.called("list-level-style-number") {
            let shown = level.number("display-levels").unwrap_or(1).clamp(1, place.max(1));
            let numbers: Vec<String> = (place - shown + 1..=place).map(|level| format!("^{level}")).collect();
            let format = level.attr("num-format").unwrap_or_default();
            let middle = if format.is_empty() { String::new() } else { numbers.join(".") };
            ListLevel::number(format_of_odt(format),
                &format!("{}{middle}{}", level.attr("num-prefix").unwrap_or_default(), level.attr("num-suffix").unwrap_or_default()),
                level.number("start-value").unwrap_or(1).max(0) as u32)
        } else {
            ListLevel::bullet(level.attr("bullet-char").and_then(|mark| mark.chars().next()).map_or('●', readable_bullet))
        };
        list.levels.push(read);
    }
    list
}

impl<'a, 'input: 'a> Reader<'a, 'input> {
    fn style(&self, family: &str, name: &str) -> Option<Node<'a, 'input>> {
        self.styles.get(&(family.to_owned(), name.to_owned())).copied()
    }

    /// The styles `name` is made of, its furthest parent first.
    fn chain(&self, family: &str, name: &str) -> Vec<Node<'a, 'input>> {
        let mut chain = Vec::new();
        let mut next = Some(name.to_owned());
        while let Some(node) = next.as_deref().and_then(|name| self.style(family, name)) {
            if chain.len() > 20 {
                break;
            }
            chain.push(node);
            next = node.attr("parent-style-name").map(str::to_owned);
        }
        chain.reverse();
        chain
    }

    /// Lays one style's properties over `look`.
    fn lay(&self, style: Node<'_, '_>, look: &mut Look) {
        if let Some(node) = style.child("paragraph-properties") {
            let paragraph = &mut look.paragraph;
            if let Some(align) = node.attr("text-align") {
                paragraph.align = match align {
                    "center" => Align::Center,
                    "end" | "right" => Align::Right,
                    "justify" if node.attr("text-align-last") == Some("justify") => Align::Distribute,
                    "justify" => Align::Justify,
                    _ => Align::Left,
                };
            }
            for (name, place) in [
                ("margin-left", &mut paragraph.left), ("margin-right", &mut paragraph.right), ("text-indent", &mut paragraph.indent),
                ("margin-top", &mut paragraph.before), ("margin-bottom", &mut paragraph.after),
            ] {
                if let Some(value) = size(node, name, self.width) {
                    *place = value;
                }
            }
            if let Some(height) = node.attr("line-height") {
                if let Some(percent) = height.strip_suffix('%').and_then(|value| value.parse::<f64>().ok()) {
                    paragraph.line = LineSpacing::Percent((percent * 1.2).round() as i32);
                } else if let Some(height) = length(height, 1200, 0) {
                    paragraph.line = LineSpacing::Fixed(height);
                }
            } else if let Some(height) = size(node, "line-height-at-least", 0) {
                paragraph.line = LineSpacing::AtLeast(height);
            } else if let Some(gap) = size(node, "line-spacing", 0) {
                paragraph.line = LineSpacing::Between(gap);
            }
            if let Some(kind) = node.attr("break-before") {
                (look.page_break, look.column_break) = (kind == "page", kind == "column");
            }
            if let Some(keep) = node.attr("keep-with-next") {
                paragraph.keep_with_next = keep == "always";
            }
            if let Some(keep) = node.attr("keep-together") {
                paragraph.keep_lines = keep == "always";
            }
            if let Some(count) = node.number("widows") {
                paragraph.widow_control = count > 1;
            }
            if let Some(fill) = node.attr("background-color") {
                paragraph.fill = parse_hex_color(fill);
            }
            borders(node, &mut paragraph.borders);
            if let Some(stops) = node.child("tab-stops") {
                paragraph.tabs = stops.each("tab-stop").into_iter().filter_map(|stop| Some(TabStop {
                    position: size(stop, "position", 0)?,
                    kind: match stop.attr("type") {
                        Some("right") => TabKind::Right,
                        Some("center") => TabKind::Center,
                        Some("char") => TabKind::Decimal,
                        _ => TabKind::Left,
                    },
                    dotted: stop.attr("leader-style").is_some_and(|style| style != "none"),
                })).collect();
            }
        }
        if let Some(node) = style.child("text-properties") {
            self.letters(node, &mut look.letters);
        }
    }

    fn letters(&self, node: Node<'_, '_>, look: &mut TextLook) {
        let font = |named: &str, family: &str| {
            node.attr(named).map(|name| self.fonts.get(name).filter(|family| !family.is_empty()).cloned().unwrap_or_else(|| name.to_owned()))
                .or_else(|| node.attr(family).map(|family| family.split(',').next().unwrap_or_default().trim().trim_matches(['\'', '"']).to_owned()))
                .filter(|name| !name.is_empty())
        };
        if let Some(font) = font("font-name", "font-family") {
            look.latin_font = font;
        }
        if let Some(font) = font("font-name-asian", "font-family-asian") {
            look.font = font;
        }
        if let Some(value) = node.attr("font-size-asian").or(node.attr("font-size")) {
            if let Some(size) = length(value, look.size, look.size) {
                look.size = size.clamp(100, 163_800);
            }
        }
        let wide = |name: &str, asian: &str| node.attr(asian).or(node.attr(name));
        if let Some(weight) = wide("font-weight", "font-weight-asian") {
            look.bold = weight == "bold" || weight.parse::<i32>().is_ok_and(|weight| weight >= 600);
        }
        if let Some(slant) = wide("font-style", "font-style-asian") {
            look.italic = slant != "normal";
        }
        if let Some(color) = node.attr("color") {
            look.color = parse_hex_color(color).unwrap_or(look.color);
        }
        if let Some(color) = node.attr("background-color") {
            look.shade = parse_hex_color(color);
        }
        if let Some(style) = node.attr("text-underline-style") {
            look.underline = match style {
                "none" => Underline::None,
                _ if node.attr("text-underline-type") == Some("double") => Underline::Double,
                "dotted" => Underline::Dotted,
                "dash" | "long-dash" | "dot-dash" | "dot-dot-dash" => Underline::Dashed,
                "wave" => Underline::Wave,
                _ => Underline::Single,
            };
            look.underline_color = node.attr("text-underline-color").and_then(parse_hex_color);
        }
        if let Some(style) = node.attr("text-line-through-style") {
            look.strike = style != "none";
        }
        if let Some(position) = node.attr("text-position") {
            let height = position.split_whitespace().next().unwrap_or_default();
            let percent = height.strip_suffix('%').and_then(|value| value.parse::<f64>().ok()).unwrap_or(0.0);
            let small = position.split_whitespace().nth(1).is_some_and(|size| size != "100%");
            look.superscript = height == "super" || (percent > 0.0 && small);
            look.subscript = height == "sub" || (percent < 0.0 && small);
            look.offset = if small { 0 } else { -percent as i32 };
        }
        if let Some(gap) = node.attr("letter-spacing") {
            look.spacing = (length(gap, look.size, 0).unwrap_or(0) * 100 / look.size.max(1)).clamp(-50, 50);
        }
        if let Some(ratio) = node.attr("text-scale").and_then(|value| value.trim_end_matches('%').parse::<f64>().ok()) {
            look.ratio = (ratio as i32).clamp(50, 200);
        }
        if let Some(outline) = node.attr("text-outline") {
            look.outline = outline == "true";
        }
        if let Some(shadow) = node.attr("text-shadow") {
            look.shadow = shadow != "none";
        }
        if let Some(relief) = node.attr("font-relief") {
            (look.emboss, look.engrave) = (relief == "embossed", relief == "engraved");
        }
    }

    fn look(&self, family: &str, name: Option<&str>, base: &Look) -> Look {
        let mut look = base.clone();
        for style in name.into_iter().flat_map(|name| self.chain(family, name)) {
            self.lay(style, &mut look);
        }
        look
    }

    /// The master page a paragraph or table starts, when its style names one.
    fn master_of(&self, node: Node<'_, '_>) -> Option<String> {
        let family = if node.called("table") { "table" } else { "paragraph" };
        self.style(family, node.attr("style-name")?)?.attr("master-page-name").filter(|name| !name.is_empty()).map(str::to_owned)
    }

    fn section(&mut self, master: &str) -> FlowSection {
        let mut section = FlowSection::default();
        let Some(master) = self.masters.get(master).or_else(|| self.masters.values().next()).copied() else { return section };
        let parts: Vec<(bool, PageKind, Node<'_, '_>)> = master.children().filter_map(|part| Some(match part.tag_name().name() {
            "header" => (true, PageKind::Both, part),
            "header-left" => (true, PageKind::Even, part),
            "footer" => (false, PageKind::Both, part),
            "footer-left" => (false, PageKind::Even, part),
            _ => return None,
        })).filter(|(_, _, part)| part.attr("display") != Some("false")).collect();
        if let Some(layout) = master.attr("page-layout-name").and_then(|name| self.layouts.get(name)) {
            if let Some(node) = layout.child("page-layout-properties") {
                let page = &mut section.page;
                page.width = size(node, "page-width", 0).unwrap_or(page.width).max(7200);
                page.height = size(node, "page-height", 0).unwrap_or(page.height).max(7200);
                let all = size(node, "margin", page.width);
                let side = |name: &str| size(node, name, page.width).or(all).unwrap_or(5669).max(0);
                let (left, right, top, bottom) = (side("margin-left"), side("margin-right"), side("margin-top"), side("margin-bottom"));
                (page.left, page.right, page.header, page.footer) = (left, right, top, bottom);
                let room = |style: &str, gap: &str| {
                    let Some(node) = layout.child(style).and_then(|style| style.child("header-footer-properties")) else { return 0 };
                    size(node, "min-height", 0).or_else(|| size(node, "height", 0)).unwrap_or(1417) + size(node, gap, 0).unwrap_or(0)
                };
                page.top = top + if parts.iter().any(|(head, ..)| *head) { room("header-style", "margin-bottom") } else { 0 };
                page.bottom = bottom + if parts.iter().any(|(head, ..)| !head) { room("footer-style", "margin-top") } else { 0 };
                if let Some(columns) = node.child("columns") {
                    page.columns = columns.number("column-count").unwrap_or(1).clamp(1, 45) as u16;
                    page.column_gap = size(columns, "column-gap", 0).unwrap_or(0);
                }
            }
        }
        self.width = section.page.column_width();
        let split = |head: bool| parts.iter().any(|(top, kind, _)| *top == head && *kind == PageKind::Even);
        let split = [split(false), split(true)];
        for (head, kind, part) in parts {
            let mut blocks = Vec::new();
            for node in part.children().filter(Node::is_element) {
                self.block(node, &mut blocks, None);
            }
            let kind = if kind == PageKind::Both && split[usize::from(head)] { PageKind::Odd } else { kind };
            if head { section.headers.push((kind, blocks)); } else { section.footers.push((kind, blocks)); }
        }
        section
    }

    fn body(&mut self, body: Node<'_, '_>, section: &mut FlowSection) {
        for node in body.children().filter(Node::is_element) {
            if let Some(master) = self.master_of(node) {
                let next = self.section(&master);
                let done = std::mem::replace(section, next);
                if !done.blocks.is_empty() {
                    self.flow.sections.push(done);
                }
            }
            let columns = node.called("section").then(|| {
                let style = self.style("section", node.attr("style-name")?)?;
                let columns = style.child("section-properties")?.child("columns")?;
                Some((columns.number("column-count")?.clamp(1, 45) as u16, size(columns, "column-gap", 0).unwrap_or(0)))
            }).flatten().filter(|(count, _)| *count > 1);
            if let Some((count, gap)) = columns {
                let plain = FlowSection { page: section.page.clone(), headers: section.headers.clone(), footers: section.footers.clone(), ..FlowSection::default() };
                // A line that only started the page goes with the columns.
                let mut done = std::mem::replace(section, plain.clone());
                let only_start = done.blocks.iter().all(|block| matches!(block, Block::Paragraph(paragraph) if paragraph.is_empty() && paragraph.look.size <= 200));
                if !only_start {
                    self.flow.sections.push(done);
                } else {
                    done.blocks.clear();
                    section.first_page_number = done.first_page_number;
                }
                (section.page.columns, section.page.column_gap) = (count, gap);
                self.width = section.page.column_width();
                self.body(node, section);
                self.width = plain.page.column_width();
                let more = node.next_siblings().skip(1).any(|next| next.is_element());
                if more {
                    self.flow.sections.push(std::mem::replace(section, plain));
                }
                continue;
            }
            self.block(node, &mut section.blocks, None);
        }
    }

    /// `list` is the list the block stands in and its level.
    fn block(&mut self, node: Node<'_, '_>, blocks: &mut Vec<Block>, list: Option<(usize, u8)>) {
        if self.depth > 60 {
            return;
        }
        self.depth += 1;
        match node.tag_name().name() {
            "p" | "h" => self.paragraph(node, blocks, None),
            "table" => {
                let table = self.table(node);
                blocks.push(Block::Table(table));
            }
            "list" => self.list(node, blocks, list),
            "section" | "index-body" | "table-of-content" | "alphabetical-index" | "illustration-index" | "table-index" | "user-index" | "bibliography"
            | "index-title" | "numbered-paragraph" | "soft-page-break" => {
                for child in node.children().filter(Node::is_element) {
                    self.block(child, blocks, None);
                }
            }
            "tracked-changes" => {}
            "frame" | "rect" | "custom-shape" | "g" | "line" => {
                // Objects on the page itself, outside any paragraph.
                let mut paragraph = FlowParagraph::default();
                let look = self.base.letters.clone();
                self.object(node, &look, &mut paragraph, blocks);
                if !paragraph.is_empty() {
                    blocks.push(Block::Paragraph(paragraph));
                }
            }
            _ => {}
        }
        self.depth -= 1;
    }

    fn list(&mut self, node: Node<'_, '_>, blocks: &mut Vec<Block>, outer: Option<(usize, u8)>) {
        let named = node.attr("style-name").and_then(|name| self.lists.get(name)).copied();
        let level = outer.map_or(0, |(_, level)| (level + 1).min(9));
        let index = named.or(outer.map(|(index, _)| index)).unwrap_or_else(|| self.flow.add_list(ListDefinition { levels: vec![ListLevel::bullet('●')] }));
        if outer.is_none() && node.attr("continue-numbering") != Some("true") && node.attr("continue-list").is_none() {
            let start = self.flow.lists[index].level(0).map_or(1, |level| level.start);
            self.counter.restart(index, 0, start);
        }
        for item in node.children().filter(Node::is_element) {
            let marked = item.called("list-item");
            if let Some(start) = item.number("start-value") {
                self.counter.restart(index, level, start.max(0) as u32);
            }
            let mut first = marked;
            for child in item.children().filter(Node::is_element) {
                match child.tag_name().name() {
                    "p" | "h" => {
                        let mark = std::mem::take(&mut first).then(|| {
                            let (marker, number) = self.counter.next(index, &self.flow.lists[index], level);
                            ListMark { list: index, level, marker, number }
                        });
                        self.paragraph(child, blocks, mark);
                    }
                    "list" => self.list(child, blocks, Some((index, level))),
                    _ => self.block(child, blocks, Some((index, level))),
                }
            }
        }
    }

    fn paragraph(&mut self, node: Node<'_, '_>, blocks: &mut Vec<Block>, list: Option<ListMark>) {
        let name = node.attr("style-name");
        let look = self.look("paragraph", name, &self.base);
        // A style made for one paragraph shows the name of the one it is based on.
        let shown = name.and_then(|name| {
            let style = self.style("paragraph", name)?;
            let own = style.parent().is_some_and(|parent| parent.called("automatic-styles"));
            let style = if own { self.style("paragraph", style.attr("parent-style-name")?)? } else { style };
            style.attr("display-name").or(style.attr("name")).filter(|name| *name != "Standard").map(str::to_owned)
        }).unwrap_or_default();
        let mut paragraph = FlowParagraph {
            style: hanging(look.paragraph.clone()), style_name: shown, list: list.filter(|mark| !mark.marker.trim().is_empty()), page_break: look.page_break,
            column_break: look.column_break, look: look.letters.clone(),
            outline: node.called("h").then(|| (node.number("outline-level").unwrap_or(1).clamp(1, 9) - 1) as u8), ..FlowParagraph::default()
        };
        let mut boxes = Vec::new();
        let mut spaced = true;
        self.inlines(node, &look.letters, &mut paragraph, &mut boxes, &mut spaced);
        blocks.push(Block::Paragraph(paragraph));
        blocks.append(&mut boxes);
    }

    /// `spaced` is whether the last letter was a space, which takes in the ones after it.
    fn inlines(&mut self, node: Node<'_, '_>, look: &TextLook, paragraph: &mut FlowParagraph, boxes: &mut Vec<Block>, spaced: &mut bool) {
        for child in node.children() {
            if child.is_text() {
                let mut shown = String::new();
                for letter in child.text().unwrap_or_default().chars() {
                    let space = matches!(letter, ' ' | '\t' | '\n' | '\r');
                    if !space {
                        shown.push(letter);
                    } else if !*spaced {
                        shown.push(' ');
                    }
                    *spaced = space;
                }
                push_text(&mut paragraph.inlines, &shown, look.clone());
                continue;
            }
            if !child.is_element() {
                continue;
            }
            match child.tag_name().name() {
                "span" => {
                    let base = Look { letters: look.clone(), ..Look::default() };
                    let own = self.look("text", child.attr("style-name"), &base).letters;
                    self.inlines(child, &own, paragraph, boxes, spaced);
                }
                "s" => {
                    push_text(&mut paragraph.inlines, &" ".repeat(child.number("c").unwrap_or(1).clamp(1, 1000) as usize), look.clone());
                    *spaced = false;
                }
                "tab" => {
                    paragraph.inlines.push(Inline::Tab(look.clone()));
                    *spaced = false;
                }
                "line-break" => {
                    paragraph.inlines.push(Inline::LineBreak(look.clone()));
                    *spaced = true;
                }
                "a" => {
                    if child.children().any(|inside| inside.called("frame")) {
                        let before = paragraph.inlines.len();
                        self.inlines(child, look, paragraph, boxes, spaced);
                        for inline in &mut paragraph.inlines[before..] {
                            if let Inline::Picture(picture) = inline {
                                picture.link = child.attr("href").map(str::to_owned);
                            }
                        }
                        continue;
                    }
                    let target = child.attr("href").unwrap_or_default().to_owned();
                    if !target.is_empty() {
                        paragraph.inlines.push(Inline::LinkStart(target.clone()));
                    }
                    let base = Look { letters: look.clone(), ..Look::default() };
                    let own = self.look("text", child.attr("style-name"), &base).letters;
                    self.inlines(child, &own, paragraph, boxes, spaced);
                    if !target.is_empty() {
                        paragraph.inlines.push(Inline::LinkEnd);
                    }
                }
                "note" => {
                    let mut blocks = Vec::new();
                    for part in child.child("note-body").into_iter().flat_map(|body| body.children()).filter(Node::is_element) {
                        self.block(part, &mut blocks, None);
                    }
                    paragraph.inlines.push(Inline::Note { end: child.attr("note-class") == Some("endnote"), blocks, look: look.clone() });
                    *spaced = false;
                }
                "page-number" => paragraph.inlines.push(Inline::PageNumber(look.clone())),
                "page-count" => paragraph.inlines.push(Inline::PageCount(look.clone())),
                "bookmark" | "bookmark-start" => {
                    if let Some(name) = child.attr("name") {
                        paragraph.inlines.push(Inline::Bookmark(name.to_owned()));
                    }
                }
                "annotation" => {
                    let said = |name: &str| child.child(name).and_then(|node| node.text()).unwrap_or_default().trim().to_owned();
                    let mut blocks = Vec::new();
                    for part in child.children().filter(|part| matches!(part.tag_name().name(), "p" | "list")) {
                        self.block(part, &mut blocks, None);
                    }
                    self.memos += 1;
                    let id = self.memos;
                    if let Some(name) = child.attr("name") {
                        self.memo_names.insert(name.to_owned(), id);
                    }
                    paragraph.inlines.push(Inline::MemoStart(FlowMemo { id, author: said("creator"), date: said("date"), blocks }));
                }
                // One without an end is at a point, and is ended there once all is read.
                "annotation-end" => {
                    if let Some(id) = child.attr("name").and_then(|name| self.memo_names.get(name)) {
                        paragraph.inlines.push(Inline::MemoEnd(*id));
                    }
                }
                "ruby" => {
                    for part in child.children().filter(Node::is_element) {
                        let held: String = part.descendants().filter_map(|node| node.is_text().then(|| node.text()).flatten()).collect();
                        let text = if part.called("ruby-text") { format!("({held})") } else { held };
                        push_text(&mut paragraph.inlines, &text, look.clone());
                    }
                }
                "frame" | "rect" | "custom-shape" | "g" | "line" | "ellipse" | "polyline" | "path" | "connector" => {
                    self.object(child, look, paragraph, boxes);
                    *spaced = false;
                }
                "bookmark-end" | "soft-page-break" | "reference-mark-end" | "change" | "change-start" | "change-end" => {}
                // Other fields show the text they hold.
                _ => self.inlines(child, look, paragraph, boxes, spaced),
            }
        }
    }

    fn object(&mut self, node: Node<'_, '_>, look: &TextLook, paragraph: &mut FlowParagraph, boxes: &mut Vec<Block>) {
        if node.called("g") {
            for child in node.children().filter(Node::is_element) {
                self.object(child, look, paragraph, boxes);
            }
            return;
        }
        let width = size(node, "width", self.width).unwrap_or(14_400).clamp(100, 200_000);
        let height = size(node, "height", self.width).unwrap_or(0).max(0);
        let held: Vec<Node<'_, '_>> = if node.called("frame") {
            node.child("text-box").map(|text| text.children().filter(Node::is_element).collect()).unwrap_or_default()
        } else {
            node.children().filter(|child| matches!(child.tag_name().name(), "p" | "h" | "list")).collect()
        };
        let image = node.each("image").into_iter().find_map(|image| image.attr("href")).map(str::to_owned);
        if let Some(index) = image.and_then(|path| self.image(&path)) {
            let style = node.attr("style-name").map(|name| self.chain("graphic", name)).unwrap_or_default();
            let property = |name: &str| style.iter().rev().find_map(|style| style.child("graphic-properties")?.attr(name));
            let place = (node.attr("anchor-type") != Some("as-char")).then(|| {
                let from_paper = property("horizontal-rel") == Some("page") && property("vertical-rel") == Some("page");
                let x = match property("horizontal-pos") {
                    Some("center") => (self.width - width) / 2,
                    Some("right") => self.width - width,
                    Some("left") => 0,
                    _ => size(node, "x", 0).unwrap_or(0),
                };
                let wrap = match property("wrap") {
                    Some("none") => Wrap::TopAndBottom,
                    Some("run-through") if property("run-through") == Some("background") => Wrap::Behind,
                    Some("run-through") => Wrap::InFront,
                    _ => Wrap::Square,
                };
                PicturePlace { x: x.max(0), y: size(node, "y", 0).unwrap_or(0).max(0), from_paper, wrap }
            });
            paragraph.inlines.push(Inline::Picture(FlowPicture {
                image: index, width, height: if height > 0 { height } else { width }, place,
                description: node.child("desc").or_else(|| node.child("title")).and_then(|text| text.text()).unwrap_or_default().to_owned(), ..FlowPicture::default()
            }));
            return;
        }
        if held.is_empty() {
            self.flow.losses.insert(if node.child("object").is_some() || node.child("object-ole").is_some() { LOST_OLE } else { LOST_SHAPES });
            return;
        }
        // A frame that only holds a picture and its caption shows the picture where it stands.
        self.flow.losses.insert(LOST_BOXES);
        let inner = width.clamp(1000, self.width.max(1000));
        let outer = std::mem::replace(&mut self.width, inner);
        let mut blocks = Vec::new();
        for child in held {
            self.block(child, &mut blocks, None);
        }
        let width = std::mem::replace(&mut self.width, outer);
        let cell = FlowCell { row_span: 1, column_span: 1, height, borders: [Edge::solid(12, 0); 4], margins: [283; 4], blocks, ..FlowCell::default() };
        boxes.push(Block::Table(FlowTable { columns: vec![width.max(1417)], rows: 1, cells: vec![cell], align: Align::Left, ..FlowTable::default() }));
    }

    fn image(&mut self, path: &str) -> Option<usize> {
        if let Some(known) = self.pictures.get(path) {
            return *known;
        }
        let image = self.package.read(path.trim_start_matches("./")).filter(|data| !data.is_empty()).map(|data| {
            let extension = image_extension(&data).map_or_else(|| path.rsplit('.').next().unwrap_or("bin").to_ascii_lowercase(), str::to_owned);
            self.flow.add_image(data, &extension)
        });
        self.pictures.insert(path.to_owned(), image);
        image
    }

    fn table(&mut self, node: Node<'_, '_>) -> FlowTable {
        let outer = self.width;
        let mut table = FlowTable { page_break: true, align: Align::Left, ..FlowTable::default() };
        let setup = node.attr("style-name").and_then(|name| self.style("table", name)).and_then(|style| style.child("table-properties"));
        if let Some(setup) = setup {
            table.align = match setup.attr("align") {
                Some("center") => Align::Center,
                Some("right") => Align::Right,
                _ => Align::Left,
            };
        }
        let mut widths: Vec<i32> = Vec::new();
        let mut rows: Vec<(Node<'_, '_>, bool)> = Vec::new();
        fn gather<'a, 'input: 'a>(node: Node<'a, 'input>, head: bool, columns: &mut Vec<Node<'a, 'input>>, rows: &mut Vec<(Node<'a, 'input>, bool)>) {
            for child in node.children().filter(Node::is_element) {
                match child.tag_name().name() {
                    "table-column" => columns.push(child),
                    "table-row" => rows.push((child, head)),
                    "table-header-rows" => gather(child, true, columns, rows),
                    "table-columns" | "table-header-columns" | "table-column-group" | "table-rows" | "table-row-group" => gather(child, head, columns, rows),
                    _ => {}
                }
            }
        }
        let mut columns = Vec::new();
        gather(node, false, &mut columns, &mut rows);
        for column in columns {
            let width = column.attr("style-name").and_then(|name| self.style("table-column", name)).and_then(|style| style.child("table-column-properties"))
                .and_then(|column| size(column, "column-width", outer)).unwrap_or(0);
            widths.extend(std::iter::repeat_n(width, column.number("number-columns-repeated").unwrap_or(1).clamp(1, 256) as usize));
        }
        widths.truncate(256);
        table.repeat_header = rows.iter().any(|(_, head)| *head);
        let mut places = Vec::new();
        let mut row = 0u16;
        for (node, head) in rows.into_iter().take(5000) {
            let height = node.attr("style-name").and_then(|name| self.style("table-row", name)).and_then(|style| style.child("table-row-properties"))
                .and_then(|row| size(row, "row-height", 0).or_else(|| size(row, "min-row-height", 0))).unwrap_or(0).clamp(0, 80_000);
            let mut column = 0u16;
            for node in node.children().filter(Node::is_element) {
                let repeated = node.number("number-columns-repeated").unwrap_or(1).clamp(1, 256) as u16;
                if !node.called("table-cell") {
                    column = column.saturating_add(repeated);
                    continue;
                }
                let span = |name: &str| node.number(name).unwrap_or(1).clamp(1, 5000) as u16;
                let (column_span, row_span) = (span("number-columns-spanned").min(256), span("number-rows-spanned"));
                for _ in 0..repeated {
                    if column >= 256 {
                        break;
                    }
                    let mut cell = FlowCell { row, column, row_span, column_span, height, header: head, margins: [0; 4], ..FlowCell::default() };
                    for style in node.attr("style-name").map(|name| self.chain("table-cell", name)).unwrap_or_default() {
                        let Some(look) = style.child("table-cell-properties") else { continue };
                        borders(look, &mut cell.borders);
                        if let Some(all) = size(look, "padding", 0) {
                            cell.margins = [all; 4];
                        }
                        for (index, name) in ["padding-left", "padding-right", "padding-top", "padding-bottom"].into_iter().enumerate() {
                            if let Some(value) = size(look, name, 0) {
                                cell.margins[index] = value;
                            }
                        }
                        if let Some(fill) = look.attr("background-color") {
                            cell.fill = parse_hex_color(fill);
                        }
                        cell.vertical = match look.attr("vertical-align") {
                            Some("middle") => CellAlign::Center,
                            Some("bottom") => CellAlign::Bottom,
                            _ => cell.vertical,
                        };
                    }
                    let from = usize::from(column).min(widths.len());
                    let to = (from + usize::from(column_span)).min(widths.len());
                    let width: i32 = widths[from..to].iter().sum();
                    places.push((usize::from(column), usize::from(column_span), width));
                    self.width = (if width > 0 { width } else { outer / 2 } - cell.margins[0] - cell.margins[1]).max(1000);
                    for child in node.children().filter(Node::is_element) {
                        self.block(child, &mut cell.blocks, None);
                    }
                    table.cells.push(cell);
                    column += 1;
                }
                // The columns a wide cell covers follow it as covered cells.
            }
            row = row.saturating_add(1);
        }
        self.width = outer;
        table.rows = row;
        let count = table.cells.iter().map(|cell| usize::from(cell.column + cell.column_span)).max().unwrap_or(0);
        for cell in &mut table.cells {
            cell.row_span = cell.row_span.min(row - cell.row).max(1);
        }
        widths.resize(count, 0);
        table.columns = if widths.iter().all(|width| *width > 0) { widths } else { solve_columns(count, &places) };
        table
    }
}
