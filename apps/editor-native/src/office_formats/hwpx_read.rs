//! An HWPX package read into a [`Flow`].
use std::collections::HashMap;

use roxmltree::Node;

use super::flow::*;
use super::package::{Package, XmlNode, parse_xml};

pub const LOST_SHAPES: &str = "그리기 개체(선·도형·글맵시)";
pub const LOST_BOXES: &str = "글상자의 자리와 모양(내용은 표로 남습니다)";
pub const LOST_EQUATIONS: &str = "수식의 모양(수식 스크립트 글자로 남습니다)";
pub const LOST_OLE: &str = "차트와 OLE 개체";
pub const LOST_FORMS: &str = "양식 개체";
pub const LOST_COMMENTS: &str = "숨은 설명";
pub const LOST_MASTER: &str = "바탕쪽";
pub const LOST_BORDER: &str = "쪽 테두리/배경";
pub const LOST_RUBY: &str = "덧말과 글자 겹침의 모양";
pub const LOST_FILLS: &str = "표 셀의 그러데이션·그림 배경";
pub const LOST_LINKED: &str = "문서에 들어 있지 않은 연결 그림";

#[derive(Default, Clone)]
struct BorderLook {
    edges: [Edge; 4],
    fill: Option<u32>,
    other_fill: bool,
}

#[derive(Clone, Copy, PartialEq)]
enum HeadKind {
    Number,
    Bullet,
    Outline,
}

#[derive(Default, Clone)]
struct ParagraphShape {
    look: ParagraphLook,
    /// Its list's kind, id and level.
    head: Option<(HeadKind, String, u8)>,
}

#[derive(Default)]
struct Tables {
    fonts: HashMap<(String, String), String>,
    borders: HashMap<String, BorderLook>,
    letters: HashMap<String, TextLook>,
    paragraphs: HashMap<String, ParagraphShape>,
    styles: HashMap<String, String>,
    numberings: HashMap<String, usize>,
    bullets: HashMap<String, usize>,
    /// Manifest item id → path in the package.
    items: HashMap<String, String>,
}

struct Reader {
    package: Package,
    tables: Tables,
    flow: Flow,
    pictures: HashMap<String, Option<usize>>,
    counter: ListCounter,
    outline: String,
    page: PageSetup,
    headers: Vec<(PageKind, Vec<Block>)>,
    footers: Vec<(PageKind, Vec<Block>)>,
    first_page_number: Option<u32>,
    fields: Vec<OpenField>,
    /// How many memos were met.
    memos: u32,
    /// Captions of the pictures of the paragraph being read, which go after it.
    captions: Vec<Block>,
    depth: usize,
}

/// What an open field is to other programs.
enum OpenField {
    Link,
    Memo(u32),
    Other,
}

/// Reads `bytes`; none when they are not an HWPX package.
pub fn read(bytes: &[u8]) -> Option<Flow> {
    let mut package = Package::open(bytes)?;
    let manifest_text = package.text("Contents/content.hpf")?;
    let manifest = parse_xml(&manifest_text)?;
    let mut tables = Tables::default();
    let mut flow = Flow {
        title: manifest.root().find("title").and_then(|node| node.text()).unwrap_or_default().trim().to_owned(),
        ..Flow::default()
    };
    for item in manifest.descendants().filter(|node| node.called("item")) {
        if let (Some(id), Some(path)) = (item.attr("id"), item.attr("href")) {
            tables.items.insert(id.to_owned(), path.to_owned());
        }
    }
    let mut sections: Vec<String> = manifest.descendants().filter(|node| node.called("itemref"))
        .filter_map(|node| tables.items.get(node.attr("idref")?).cloned())
        .filter(|path| path.contains("section") && path.ends_with(".xml")).collect();
    if sections.is_empty() {
        sections = package.names().into_iter().filter(|name| name.starts_with("Contents/section") && name.ends_with(".xml")).collect();
        sections.sort_by_key(|name| (name.len(), name.clone()));
    }
    let halved = package.text("version.xml").as_deref().and_then(|text| {
        parse_xml(text)?.root_element().attr("xmlVersion")?.parse::<f64>().ok()
    }).is_none_or(|version| version < 1.4);
    let head_text = package.text("Contents/header.xml")?;
    read_head(&parse_xml(&head_text)?, &mut tables, &mut flow, halved);

    let mut reader = Reader {
        package, tables, flow, pictures: HashMap::new(), counter: ListCounter::default(), outline: String::new(),
        page: PageSetup::default(), headers: Vec::new(), footers: Vec::new(), first_page_number: None, fields: Vec::new(),
        memos: 0, captions: Vec::new(), depth: 0,
    };
    for path in sections {
        let text = reader.package.text(&path)?;
        let document = parse_xml(&text)?;
        reader.section(document.root_element());
    }
    Some(reader.flow)
}

/// The children of `node`, with each hp:switch replaced by what its first case holds, and whether
/// they came from one (its lengths are then plain HWPUNIT).
fn resolved<'a, 'input: 'a>(node: Node<'a, 'input>) -> Vec<(Node<'a, 'input>, bool)> {
    let mut found = Vec::new();
    for child in node.children().filter(Node::is_element) {
        if !child.called("switch") {
            found.push((child, false));
        } else if let Some(case) = child.child("case") {
            found.extend(case.children().filter(Node::is_element).map(|node| (node, true)));
        } else if let Some(default) = child.child("default") {
            found.extend(default.children().filter(Node::is_element).map(|node| (node, false)));
        }
    }
    found
}

fn color(text: Option<&str>) -> Option<u32> {
    text.filter(|text| !text.eq_ignore_ascii_case("none")).and_then(parse_hex_color)
}

fn edge(node: Node<'_, '_>) -> Edge {
    let kind = match node.attr("type").unwrap_or("NONE") {
        "NONE" => EdgeKind::None,
        "DASH" | "LONG_DASH" | "DASH_DOT" | "DASH_DOT_DOT" => EdgeKind::Dash,
        "DOT" | "CIRCLE" => EdgeKind::Dot,
        "DOUBLE_SLIM" | "SLIM_THICK" | "THICK_SLIM" | "SLIM_THICK_SLIM" | "DOUBLE_WAVE" => EdgeKind::Double,
        _ => EdgeKind::Solid,
    };
    let width = node.attr("width").and_then(|text| text.trim().trim_end_matches("mm").trim().parse::<f64>().ok()).unwrap_or(0.12);
    Edge { kind, width: (width * 100.0).round() as i32, color: color(node.attr("color")).unwrap_or(0) }
}

fn read_head(head: &roxmltree::Document<'_>, tables: &mut Tables, flow: &mut Flow, halved: bool) {
    let mut tabs: HashMap<String, Vec<TabStop>> = HashMap::new();
    for node in head.descendants().filter(|node| node.is_element()) {
        let id = || node.attr("id").unwrap_or_default().to_owned();
        match node.tag_name().name() {
            "fontface" => {
                let language = node.attr("lang").unwrap_or_default();
                for font in node.each("font") {
                    if let (Some(id), Some(face)) = (font.attr("id"), font.attr("face")) {
                        tables.fonts.insert((language.to_owned(), id.to_owned()), face.to_owned());
                    }
                }
            }
            "borderFill" => {
                let mut look = BorderLook::default();
                for (index, name) in ["leftBorder", "rightBorder", "topBorder", "bottomBorder"].into_iter().enumerate() {
                    if let Some(line) = node.child(name) {
                        look.edges[index] = edge(line);
                    }
                }
                if let Some(fill) = node.child("fillBrush") {
                    look.fill = fill.child("winBrush").and_then(|brush| color(brush.attr("faceColor")));
                    if let Some(gradient) = fill.child("gradation") {
                        look.fill = look.fill.or_else(|| color(gradient.child("color")?.attr("value")));
                        look.other_fill = true;
                    }
                    look.other_fill |= fill.child("imgBrush").is_some();
                }
                tables.borders.insert(id(), look);
            }
            "charPr" => {
                let look = letter_look(node, tables);
                tables.letters.insert(id(), look);
            }
            "tabPr" => {
                let stops = resolved(node).into_iter().filter(|(item, _)| item.called("tabItem")).filter_map(|(item, physical)| {
                    let position = item.number("pos")?;
                    Some(TabStop {
                        position: if physical { position } else { position / 2 },
                        kind: match item.attr("type") {
                            Some("RIGHT") => TabKind::Right,
                            Some("CENTER") => TabKind::Center,
                            Some("DECIMAL") => TabKind::Decimal,
                            _ => TabKind::Left,
                        },
                        dotted: item.attr("leader").is_some_and(|leader| leader != "NONE"),
                    })
                }).collect();
                tabs.insert(id(), stops);
            }
            "numbering" => {
                let mut list = ListDefinition::default();
                for (item, _) in resolved(node).into_iter().filter(|(item, _)| item.called("paraHead")) {
                    list.levels.push(ListLevel::number(
                        item.attr("numFormat").unwrap_or("DIGIT"), item.text().unwrap_or_default(),
                        item.number("start").map_or(1, |start| start.max(0) as u32),
                    ));
                }
                let index = flow.add_list(list);
                tables.numberings.insert(id(), index);
            }
            "bullet" => {
                let mark = node.attr("char").and_then(|text| text.chars().next()).filter(|mark| *mark != '\0').unwrap_or('●');
                let index = flow.add_list(ListDefinition { levels: vec![ListLevel::bullet(readable_bullet(mark))] });
                tables.bullets.insert(id(), index);
            }
            "paraPr" => {
                let shape = paragraph_shape(node, tables, &tabs, halved);
                tables.paragraphs.insert(id(), shape);
            }
            "style" if node.attr("type") != Some("CHAR") => {
                tables.styles.insert(id(), node.attr("name").unwrap_or_default().to_owned());
            }
            _ => {}
        }
    }
}

/// A bullet from a symbol font's private area as the character it looks like.
pub fn readable_bullet(mark: char) -> char {
    match mark {
        '\u{F06C}' | '\u{F0B7}' => '●',
        '\u{F06E}' => '■',
        '\u{F075}' => '◆',
        '\u{F0FC}' => '✓',
        '\u{F0A7}' => '▪',
        '\u{F0D8}' => '➢',
        mark if ('\u{E000}'..='\u{F8FF}').contains(&mark) => '•',
        mark => mark,
    }
}

fn letter_look(node: Node<'_, '_>, tables: &Tables) -> TextLook {
    let shown = |name: &str| node.child(name).is_some_and(|child| {
        child.attr("type").or(child.attr("shape")) != Some("NONE")
    });
    let hangul_value = |name: &str| node.child(name).and_then(|child| child.number("hangul"));
    let font = |language: &str, table: &str| node.child("fontRef").and_then(|child| child.attr(language))
        .and_then(|id| tables.fonts.get(&(table.to_owned(), id.to_owned()))).cloned();
    let hangul = font("hangul", "HANGUL").unwrap_or_else(|| "함초롬바탕".into());
    TextLook {
        latin_font: font("latin", "LATIN").unwrap_or_else(|| hangul.clone()),
        font: hangul,
        size: node.number("height").unwrap_or(1000).clamp(100, 409_600),
        bold: node.child("bold").is_some(),
        italic: node.child("italic").is_some(),
        underline: node.child("underline").filter(|line| line.attr("type") == Some("BOTTOM")).map_or(Underline::None, |line| {
            match line.attr("shape").unwrap_or("SOLID") {
                "DOUBLE_SLIM" | "SLIM_THICK" | "THICK_SLIM" | "SLIM_THICK_SLIM" => Underline::Double,
                "DOT" | "CIRCLE" => Underline::Dotted,
                "DASH" | "LONG_DASH" | "DASH_DOT" | "DASH_DOT_DOT" => Underline::Dashed,
                "WAVE" | "DOUBLE_WAVE" => Underline::Wave,
                _ => Underline::Single,
            }
        }),
        underline_color: node.child("underline").and_then(|line| color(line.attr("color"))),
        strike: shown("strikeout"),
        superscript: node.child("supscript").is_some(),
        subscript: node.child("subscript").is_some(),
        color: color(node.attr("textColor")).unwrap_or(0),
        shade: color(node.attr("shadeColor")),
        spacing: hangul_value("spacing").unwrap_or(0),
        ratio: hangul_value("ratio").unwrap_or(100),
        offset: hangul_value("offset").unwrap_or(0),
        outline: shown("outline"),
        shadow: shown("shadow"),
        emboss: node.child("emboss").is_some(),
        engrave: node.child("engrave").is_some(),
    }
}

fn paragraph_shape(node: Node<'_, '_>, tables: &Tables, tabs: &HashMap<String, Vec<TabStop>>, halved: bool) -> ParagraphShape {
    let mut shape = ParagraphShape::default();
    let look = &mut shape.look;
    let flag = |node: Node<'_, '_>, name: &str| node.attr(name).is_some_and(|value| value == "1" || value == "true");
    if let Some(stops) = node.attr("tabPrIDRef").and_then(|id| tabs.get(id)) {
        look.tabs.clone_from(stops);
    }
    for (child, physical) in resolved(node) {
        let length = |value: i32| if physical || !halved { value } else { value / 2 };
        match child.tag_name().name() {
            "align" => look.align = match child.attr("horizontal") {
                Some("LEFT") => Align::Left,
                Some("RIGHT") => Align::Right,
                Some("CENTER") => Align::Center,
                Some("DISTRIBUTE" | "DISTRIBUTE_SPACE") => Align::Distribute,
                _ => Align::Justify,
            },
            "heading" => {
                let level = child.number("level").unwrap_or(0).clamp(0, 9) as u8;
                let kind = match child.attr("type") {
                    Some("NUMBER") => Some(HeadKind::Number),
                    Some("BULLET") => Some(HeadKind::Bullet),
                    Some("OUTLINE") => Some(HeadKind::Outline),
                    _ => None,
                };
                shape.head = kind.map(|kind| (kind, child.attr("idRef").unwrap_or("0").to_owned(), level));
            }
            "breakSetting" => {
                look.widow_control = flag(child, "widowOrphan");
                look.keep_with_next = flag(child, "keepWithNext");
                look.keep_lines = flag(child, "keepLines");
                look.page_break_before = flag(child, "pageBreakBefore");
            }
            "margin" => {
                for side in child.children().filter(Node::is_element) {
                    let value = length(side.number("value").unwrap_or(0));
                    match side.tag_name().name() {
                        "intent" => look.indent = value,
                        "left" => look.left = value,
                        "right" => look.right = value,
                        "prev" => look.before = value,
                        "next" => look.after = value,
                        _ => {}
                    }
                }
            }
            "lineSpacing" => {
                let value = child.number("value").unwrap_or(160);
                let room = if physical { value } else { value / 2 };
                look.line = match child.attr("type") {
                    Some("FIXED") => LineSpacing::Fixed(room),
                    Some("AT_LEAST") => LineSpacing::AtLeast(room),
                    Some("BETWEEN_LINES") => LineSpacing::Between(room),
                    _ => LineSpacing::Percent(value),
                };
            }
            "border" => {
                if let Some(border) = child.attr("borderFillIDRef").and_then(|id| tables.borders.get(id)) {
                    look.borders = border.edges;
                    look.fill = border.fill;
                }
            }
            _ => {}
        }
    }
    shape
}

impl Reader {
    fn section(&mut self, root: Node<'_, '_>) {
        self.headers.clear();
        self.footers.clear();
        self.first_page_number = None;
        let mut blocks = Vec::new();
        for (index, paragraph) in root.each("p").into_iter().enumerate() {
            if index > 0 && paragraph.each("run").iter().any(|run| run.child("secPr").is_some()) {
                self.close_section(&mut blocks);
            }
            self.paragraph(paragraph, &mut blocks);
        }
        self.close_section(&mut blocks);
    }

    fn close_section(&mut self, blocks: &mut Vec<Block>) {
        self.flow.sections.push(FlowSection {
            page: self.page.clone(), headers: std::mem::take(&mut self.headers), footers: std::mem::take(&mut self.footers),
            blocks: std::mem::take(blocks), first_page_number: self.first_page_number.take(),
        });
    }

    fn page_setup(&mut self, node: Node<'_, '_>) {
        let mut page = PageSetup::default();
        if let Some(paper) = node.child("pagePr") {
            page.width = paper.number("width").unwrap_or(page.width);
            page.height = paper.number("height").unwrap_or(page.height);
            // Hangul keeps the paper upright and marks a page laid on its side NARROWLY.
            if paper.attr("landscape") == Some("NARROWLY") && page.width < page.height {
                std::mem::swap(&mut page.width, &mut page.height);
            }
            if let Some(margin) = paper.child("margin") {
                let side = |name: &str| margin.number(name).unwrap_or(0);
                page.left = side("left") + side("gutter");
                page.right = side("right");
                page.header = side("top");
                page.top = side("top") + side("header");
                page.footer = side("bottom");
                page.bottom = side("bottom") + side("footer");
            }
        }
        self.page = page;
        self.outline = node.attr("outlineShapeIDRef").unwrap_or_default().to_owned();
        self.first_page_number = node.child("startNum").and_then(|start| start.number("page")).filter(|page| *page > 0).map(|page| page as u32);
        if node.attr("masterPageCnt").is_some_and(|count| count != "0") {
            self.flow.losses.insert(LOST_MASTER);
        }
        let bordered = node.each("pageBorderFill").iter().any(|border| {
            border.attr("borderFillIDRef").and_then(|id| self.tables.borders.get(id))
                .is_some_and(|look| look.fill.is_some() || look.other_fill || look.edges.iter().any(Edge::shown))
        });
        if bordered {
            self.flow.losses.insert(LOST_BORDER);
        }
    }

    fn sub_list(&mut self, owner: Node<'_, '_>) -> Vec<Block> {
        let mut blocks = Vec::new();
        if self.depth > 40 {
            return blocks;
        }
        self.depth += 1;
        if let Some(list) = owner.child("subList") {
            for paragraph in list.each("p") {
                self.paragraph(paragraph, &mut blocks);
            }
        }
        self.depth -= 1;
        blocks
    }

    fn paragraph(&mut self, node: Node<'_, '_>, blocks: &mut Vec<Block>) {
        let shape = node.attr("paraPrIDRef").and_then(|id| self.tables.paragraphs.get(id)).cloned().unwrap_or_default();
        let runs = node.each("run");
        let look_of = |tables: &Tables, run: &Node<'_, '_>| run.attr("charPrIDRef")
            .and_then(|id| tables.letters.get(id)).cloned().unwrap_or_default();
        let mut paragraph = FlowParagraph {
            style: shape.look.clone(),
            style_name: node.attr("styleIDRef").and_then(|id| self.tables.styles.get(id)).cloned().unwrap_or_default(),
            page_break: node.attr("pageBreak") == Some("1"),
            column_break: node.attr("columnBreak") == Some("1"),
            look: runs.first().map(|run| look_of(&self.tables, run)).unwrap_or_default(),
            ..FlowParagraph::default()
        };
        // A section's definition must be known before its outline numbers are made.
        if self.depth == 0 {
            for run in &runs {
                if let Some(section) = run.child("secPr") {
                    self.page_setup(section);
                }
            }
        }
        if let Some((kind, id, level)) = &shape.head {
            let found = match kind {
                HeadKind::Number => self.tables.numberings.get(id),
                HeadKind::Bullet => self.tables.bullets.get(id),
                HeadKind::Outline => {
                    paragraph.outline = Some(*level);
                    self.tables.numberings.get(&self.outline).or_else(|| self.tables.numberings.get(id))
                }
            }.copied();
            if let Some(index) = found {
                let (marker, number) = self.counter.next(index, &self.flow.lists[index], *level);
                if !marker.is_empty() {
                    paragraph.list = Some(ListMark { list: index, level: *level, marker, number });
                }
            }
        }
        let first = blocks.len();
        let mut held = false;
        let outer_captions = std::mem::take(&mut self.captions);
        for run in &runs {
            let look = look_of(&self.tables, run);
            for child in run.children().filter(Node::is_element) {
                for (mut table, in_line) in self.run_child(child, &look, &mut paragraph.inlines) {
                    held = true;
                    // A table stands by itself: what comes before it in the paragraph goes first.
                    if !paragraph.is_empty() && in_line {
                        let rest = FlowParagraph { inlines: Vec::new(), page_break: false, column_break: false, list: None, ..paragraph.clone() };
                        blocks.push(Block::Paragraph(std::mem::replace(&mut paragraph, rest)));
                    }
                    if in_line && table.align == Align::Justify {
                        table.align = paragraph.style.align;
                    }
                    if paragraph.page_break && blocks.len() == first {
                        paragraph.page_break = false;
                        blocks.push(Block::Paragraph(page_break_paragraph()));
                    }
                    blocks.push(Block::Table(table));
                }
            }
        }
        if !held || !paragraph.is_empty() {
            blocks.push(Block::Paragraph(paragraph));
        }
        blocks.append(&mut std::mem::replace(&mut self.captions, outer_captions));
    }

    /// Adds what `node` shows to `inlines`; returns the tables (and text boxes) it holds, each
    /// with whether it sits in the line.
    fn run_child(&mut self, node: Node<'_, '_>, look: &TextLook, inlines: &mut Vec<Inline>) -> Vec<(FlowTable, bool)> {
        let mut tables = Vec::new();
        match node.tag_name().name() {
            "t" => text(node, look, inlines),
            "tbl" => {
                let in_line = node.child("pos").is_none_or(|pos| pos.attr("treatAsChar") == Some("1"));
                tables.push((self.table(node), in_line));
            }
            "pic" => {
                if let Some(picture) = self.picture(node) {
                    inlines.push(Inline::Picture(picture));
                }
                if let Some(caption) = node.child("caption") {
                    let mut text = self.sub_list(caption);
                    self.captions.append(&mut text);
                }
            }
            "ctrl" => {
                for control in node.children().filter(Node::is_element) {
                    self.control(control, look, inlines);
                }
            }
            "equation" => {
                self.flow.losses.insert(LOST_EQUATIONS);
                let script = node.child("script").and_then(|script| script.text()).unwrap_or_default().trim().to_owned();
                push_text(inlines, &script, TextLook { italic: true, ..look.clone() });
            }
            "dutmal" => {
                self.flow.losses.insert(LOST_RUBY);
                let part = |name: &str| node.child(name).and_then(|part| part.text()).unwrap_or_default().to_owned();
                let (main, sub) = (part("mainText"), part("subText"));
                push_text(inlines, &if sub.is_empty() { main } else { format!("{main}({sub})") }, look.clone());
            }
            "compose" => {
                self.flow.losses.insert(LOST_RUBY);
                push_text(inlines, node.attr("composeText").unwrap_or_default(), look.clone());
            }
            "rect" | "ellipse" | "polygon" | "curve" | "arc" | "line" | "connectLine" | "container" | "textart" => {
                tables.extend(self.shape(node, inlines).into_iter().map(|table| (table, false)));
            }
            "ole" | "chart" | "video" => {
                self.flow.losses.insert(LOST_OLE);
            }
            "switch" => {
                // A chart with an OLE fallback.
                let held = node.children().filter(Node::is_element).find_map(|part| part.children().find(Node::is_element));
                if let Some(child) = held {
                    return self.run_child(child, look, inlines);
                }
            }
            "btn" | "checkBtn" | "radioBtn" | "comboBox" | "edit" | "listBox" | "scrollBar" => {
                self.flow.losses.insert(LOST_FORMS);
                push_text(inlines, node.attr("captionText").or(node.attr("caption")).unwrap_or_default(), look.clone());
            }
            _ => {}
        }
        tables
    }

    /// A drawing object: the pictures in it stay, and its text becomes a one-cell table.
    fn shape(&mut self, node: Node<'_, '_>, inlines: &mut Vec<Inline>) -> Vec<FlowTable> {
        let mut tables = Vec::new();
        if node.called("container") {
            for child in node.children().filter(Node::is_element) {
                match child.tag_name().name() {
                    "pic" => inlines.extend(self.picture(child).map(Inline::Picture)),
                    "container" | "rect" | "ellipse" | "polygon" | "curve" | "arc" | "line" | "connectLine" => {
                        tables.extend(self.shape(child, inlines));
                    }
                    _ => {}
                }
            }
            return tables;
        }
        let Some(text) = node.child("drawText") else {
            self.flow.losses.insert(LOST_SHAPES);
            return tables;
        };
        self.flow.losses.insert(LOST_BOXES);
        let size = node.child("sz").or_else(|| node.child("curSz")).or_else(|| node.child("orgSz"));
        let width = size.and_then(|size| size.number("width")).unwrap_or(14173).clamp(1417, self.page.text_width().max(1417));
        let height = size.and_then(|size| size.number("height")).unwrap_or(0).max(0);
        let line = node.child("lineShape").filter(|line| line.attr("style") != Some("NONE"));
        let border = line.map_or(Edge::default(), |line| Edge::solid(
            (f64::from(line.number("width").unwrap_or(33)) / MM * 100.0).round().max(10.0) as i32, color(line.attr("color")).unwrap_or(0),
        ));
        let side = |name: &str| text.child("textMargin").and_then(|margin| margin.number(name)).unwrap_or(283);
        let cell = FlowCell {
            row_span: 1, column_span: 1, height, borders: [border; 4],
            margins: [side("left"), side("right"), side("top"), side("bottom")],
            fill: node.child("fillBrush").and_then(|fill| fill.child("winBrush")).and_then(|brush| color(brush.attr("faceColor"))),
            vertical: vertical(text.child("subList")), blocks: self.sub_list(text), ..FlowCell::default()
        };
        tables.push(FlowTable { columns: vec![width], rows: 1, cells: vec![cell], align: Align::Left, ..FlowTable::default() });
        tables
    }

    fn control(&mut self, node: Node<'_, '_>, look: &TextLook, inlines: &mut Vec<Inline>) {
        match node.tag_name().name() {
            "colPr" if self.depth == 0 => {
                self.page.columns = node.number("colCount").unwrap_or(1).clamp(1, 255) as u16;
                self.page.column_gap = node.number("sameGap").filter(|gap| *gap > 0).unwrap_or_else(|| {
                    node.child("colSz").and_then(|size| size.number("gap")).unwrap_or(0)
                });
            }
            "header" | "footer" => {
                let kind = match node.attr("applyPageType") {
                    Some("EVEN") => PageKind::Even,
                    Some("ODD") => PageKind::Odd,
                    _ => PageKind::Both,
                };
                let blocks = self.sub_list(node);
                let list = if node.called("header") { &mut self.headers } else { &mut self.footers };
                // The section's first one of each kind stands: other formats cannot change it midway.
                if !list.iter().any(|(known, _)| *known == kind) {
                    list.push((kind, blocks));
                }
            }
            "footNote" | "endNote" => {
                let blocks = self.sub_list(node);
                inlines.push(Inline::Note { end: node.called("endNote"), blocks, look: look.clone() });
            }
            "autoNum" => match node.attr("numType") {
                Some("PAGE") => inlines.push(Inline::PageNumber(look.clone())),
                Some("TOTAL_PAGE") => inlines.push(Inline::PageCount(look.clone())),
                Some("FOOTNOTE" | "ENDNOTE") => {}
                _ => push_text(inlines, node.attr("num").unwrap_or("1"), look.clone()),
            },
            "pageNum" => self.page_number(node, look),
            "newNum" if node.attr("numType") == Some("PAGE") => {
                self.first_page_number = node.number("num").map(|number| number.max(1) as u32);
            }
            "fieldBegin" => {
                let target = (node.attr("type") == Some("HYPERLINK")).then(|| {
                    node.descendants().find(|item| item.called("stringParam") && item.attr("name") == Some("Command"))
                        .and_then(|item| item.text()).map(link_target)
                }).flatten().filter(|target| !target.is_empty());
                if node.attr("type") == Some("MEMO") {
                    let said = |name: &str| node.descendants().find(|item| item.called("stringParam") && item.attr("name") == Some(name))
                        .and_then(|item| item.text()).unwrap_or_default().trim().to_owned();
                    self.memos += 1;
                    let id = self.memos;
                    // "MEMO/shape/number/time/time/author/".
                    let author = Some(said("Author")).filter(|author| !author.is_empty())
                        .unwrap_or_else(|| said("Command").split('/').nth(5).unwrap_or_default().to_owned());
                    let memo = FlowMemo { id, author, date: said("CreateDateTime"), blocks: self.sub_list(node) };
                    self.fields.push(OpenField::Memo(id));
                    inlines.push(Inline::MemoStart(memo));
                    return;
                }
                self.fields.push(if target.is_some() { OpenField::Link } else { OpenField::Other });
                inlines.extend(target.map(Inline::LinkStart));
            }
            "fieldEnd" => match self.fields.pop() {
                Some(OpenField::Link) => inlines.push(Inline::LinkEnd),
                Some(OpenField::Memo(id)) => inlines.push(Inline::MemoEnd(id)),
                _ => {}
            },
            "bookmark" => {
                if let Some(name) = node.attr("name").filter(|name| !name.is_empty()) {
                    inlines.push(Inline::Bookmark(name.to_owned()));
                }
            }
            "hiddenComment" => {
                self.flow.losses.insert(LOST_COMMENTS);
            }
            _ => {}
        }
    }

    /// 쪽 번호 매기기 becomes a paragraph of the header or footer it stands in.
    fn page_number(&mut self, node: Node<'_, '_>, look: &TextLook) {
        let position = node.attr("pos").unwrap_or("BOTTOM_CENTER");
        if position == "NONE" {
            return;
        }
        let align = if position.ends_with("CENTER") {
            Align::Center
        } else if position.ends_with("RIGHT") || position.starts_with("OUTSIDE") {
            Align::Right
        } else {
            Align::Left
        };
        let side = node.attr("sideChar").map(str::trim).unwrap_or_default();
        let mut inlines = Vec::new();
        if !side.is_empty() {
            push_text(&mut inlines, &format!("{side} "), look.clone());
        }
        inlines.push(Inline::PageNumber(look.clone()));
        if !side.is_empty() {
            push_text(&mut inlines, &format!(" {side}"), look.clone());
        }
        let paragraph = Block::Paragraph(FlowParagraph {
            style: ParagraphLook { align, ..ParagraphLook::default() }, inlines, look: look.clone(), ..FlowParagraph::default()
        });
        let list = if position.contains("TOP") { &mut self.headers } else { &mut self.footers };
        if list.is_empty() {
            list.push((PageKind::Both, Vec::new()));
        }
        for (_, blocks) in list {
            blocks.push(paragraph.clone());
        }
    }

    fn table(&mut self, node: Node<'_, '_>) -> FlowTable {
        let columns = node.number("colCnt").unwrap_or(0).clamp(0, 4096) as usize;
        let mut table = FlowTable {
            rows: node.number("rowCnt").unwrap_or(0).clamp(0, 65_535) as u16, repeat_header: node.attr("repeatHeader") == Some("1"),
            page_break: node.attr("pageBreak").is_some_and(|value| value != "NONE"), ..FlowTable::default()
        };
        if let Some(pos) = node.child("pos").filter(|pos| pos.attr("treatAsChar") != Some("1")) {
            table.align = match pos.attr("horzAlign") {
                Some("CENTER") => Align::Center,
                Some("RIGHT") => Align::Right,
                _ => Align::Left,
            };
        }
        const SIDES: [&str; 4] = ["left", "right", "top", "bottom"];
        let inner = SIDES.map(|name| node.child("inMargin").and_then(|margin| margin.number(name)).unwrap_or(141));
        let mut widths: Vec<(usize, usize, i32)> = Vec::new();
        for row in node.each("tr") {
            for cell in row.each("tc") {
                let number = |child: &str, name: &str, least: i32| cell.child(child).and_then(|child| child.number(name)).unwrap_or(least).max(least);
                let border = cell.attr("borderFillIDRef").and_then(|id| self.tables.borders.get(id)).cloned().unwrap_or_default();
                if border.other_fill {
                    self.flow.losses.insert(LOST_FILLS);
                }
                let margins = if cell.attr("hasMargin") == Some("1") { SIDES.map(|name| number("cellMargin", name, 0)) } else { inner };
                let read = FlowCell {
                    row: number("cellAddr", "rowAddr", 0) as u16, column: number("cellAddr", "colAddr", 0) as u16,
                    row_span: number("cellSpan", "rowSpan", 1) as u16, column_span: number("cellSpan", "colSpan", 1) as u16,
                    height: number("cellSz", "height", 0), borders: border.edges, fill: border.fill, margins,
                    vertical: vertical(cell.child("subList")), header: cell.attr("header") == Some("1"),
                    blocks: self.sub_list(cell),
                };
                widths.push((usize::from(read.column), usize::from(read.column_span), number("cellSz", "width", 0)));
                table.cells.push(read);
            }
        }
        table.columns = solve_columns(columns, &widths);
        if let Some(caption) = node.child("caption") {
            table.caption_above = caption.attr("side") == Some("TOP");
            table.caption = self.sub_list(caption);
        }
        table
    }

    fn picture(&mut self, node: Node<'_, '_>) -> Option<FlowPicture> {
        let id = node.child("img")?.attr("binaryItemIDRef")?.to_owned();
        let known = self.pictures.get(&id).copied();
        let image = known.unwrap_or_else(|| {
            let path = self.tables.items.get(&id).cloned().unwrap_or_default();
            let data = self.package.read(&path).filter(|data| !data.is_empty());
            let image = data.map(|data| {
                let extension = image_extension(&data).map_or_else(
                    || path.rsplit('.').next().unwrap_or("bin").to_ascii_lowercase(), str::to_owned);
                self.flow.add_image(data, &extension)
            });
            self.pictures.insert(id, image);
            image
        });
        let Some(image) = image else {
            self.flow.losses.insert(LOST_LINKED);
            return None;
        };
        let size = |name: &str| {
            [node.child("sz"), node.child("curSz"), node.child("orgSz")].into_iter().flatten()
                .filter_map(|size| size.number(name)).find(|size| *size > 0).unwrap_or(7200)
        };
        let mut picture = FlowPicture {
            image, width: size("width"), height: size("height"),
            description: node.child("shapeComment").and_then(|comment| comment.text()).unwrap_or_default().trim().to_owned(),
            link: node.attr("href").filter(|href| !href.is_empty()).map(link_target), ..FlowPicture::default()
        };
        if let (Some(clip), Some(dimensions)) = (node.child("imgClip"), node.child("imgDim")) {
            let (width, height) = (dimensions.number("dimwidth").unwrap_or(0), dimensions.number("dimheight").unwrap_or(0));
            let side = |name: &str| i64::from(clip.number(name).unwrap_or(0));
            if width > 0 && height > 0 && side("right") > side("left") && side("bottom") > side("top") {
                let part = |cut: i64, whole: i32| (cut * 1000 / i64::from(whole)).clamp(0, 999) as i32;
                let crop = [
                    part(side("left"), width), part(i64::from(width) - side("right"), width),
                    part(side("top"), height), part(i64::from(height) - side("bottom"), height),
                ];
                // Rounding in the file is not a crop.
                if crop.iter().any(|cut| *cut > 4) && crop[0] + crop[1] < 1000 && crop[2] + crop[3] < 1000 {
                    picture.crop = crop;
                }
            }
        }
        if let Some(pos) = node.child("pos").filter(|pos| pos.attr("treatAsChar") != Some("1")) {
            // Its height on the page counts from the paper or from its paragraph; what lies across
            // is measured from the same one.
            let from_paper = matches!(pos.attr("vertRelTo"), Some("PAPER" | "PAGE"));
            let (left, room) = match pos.attr("horzRelTo") {
                Some("PAPER") => (if from_paper { 0 } else { -self.page.left }, self.page.width),
                Some("PAGE") => (if from_paper { self.page.left } else { 0 }, self.page.text_width()),
                _ => (if from_paper { self.page.left } else { 0 }, self.page.column_width()),
            };
            let offset = pos.number("horzOffset").unwrap_or(0);
            let x = left + match pos.attr("horzAlign") {
                Some("CENTER") => (room - picture.width) / 2 + offset,
                Some("RIGHT" | "OUTSIDE") => room - picture.width - offset,
                _ => offset,
            };
            let (top, tall) = match pos.attr("vertRelTo") {
                Some("PAPER") => (0, self.page.height),
                Some("PAGE") => (self.page.top, self.page.height - self.page.top - self.page.bottom),
                _ => (0, picture.height),
            };
            let drop = pos.number("vertOffset").unwrap_or(0);
            let y = top + match pos.attr("vertAlign") {
                Some("CENTER") => (tall - picture.height) / 2 + drop,
                Some("BOTTOM" | "OUTSIDE") => tall - picture.height - drop,
                _ => drop,
            };
            picture.place = Some(PicturePlace {
                x, y, from_paper,
                wrap: match node.attr("textWrap") {
                    Some("TOP_AND_BOTTOM") => Wrap::TopAndBottom,
                    Some("BEHIND_TEXT") => Wrap::Behind,
                    Some("IN_FRONT_OF_TEXT") => Wrap::InFront,
                    _ => Wrap::Square,
                },
            });
        }
        Some(picture)
    }
}

/// A line as good as unseen that starts a new page before a table.
pub fn page_break_paragraph() -> FlowParagraph {
    FlowParagraph {
        page_break: true, look: TextLook { size: 100, ..TextLook::default() },
        style: ParagraphLook { line: LineSpacing::Percent(100), ..ParagraphLook::default() }, ..FlowParagraph::default()
    }
}

fn text(node: Node<'_, '_>, look: &TextLook, inlines: &mut Vec<Inline>) {
    let mut marked: Option<u32> = None;
    for child in node.children() {
        let shown = match marked {
            Some(color) => TextLook { shade: Some(color), ..look.clone() },
            None => look.clone(),
        };
        if child.is_text() {
            push_text(inlines, child.text().unwrap_or_default(), shown);
            continue;
        }
        match child.tag_name().name() {
            "tab" => inlines.push(Inline::Tab(shown)),
            "lineBreak" => inlines.push(Inline::LineBreak(shown)),
            "nbSpace" => push_text(inlines, "\u{A0}", shown),
            "fwSpace" => push_text(inlines, "\u{2002}", shown),
            "hyphen" => push_text(inlines, "\u{AD}", shown),
            "markpenBegin" => marked = color(child.attr("color").or(child.attr("beginColor"))),
            "markpenEnd" => marked = None,
            _ => {}
        }
    }
}

fn vertical(list: Option<Node<'_, '_>>) -> CellAlign {
    match list.and_then(|list| list.attr("vertAlign")) {
        Some("CENTER") => CellAlign::Center,
        Some("BOTTOM") => CellAlign::Bottom,
        _ => CellAlign::Top,
    }
}

/// Adds `text` to the last run when it looks the same.
pub fn push_text(inlines: &mut Vec<Inline>, text: &str, look: TextLook) {
    if text.is_empty() {
        return;
    }
    if let Some(Inline::Text(last, known)) = inlines.last_mut()
        && *known == look
    {
        last.push_str(text);
        return;
    }
    inlines.push(Inline::Text(text.to_owned(), look));
}

/// The address a Hangul link command leads to: `\` before a separator is an escape, and the
/// description after `|` and the three kinds after `;` are left out.
pub fn link_target(command: &str) -> String {
    let mut target = String::new();
    let mut letters = command.chars().peekable();
    while let Some(letter) = letters.next() {
        match letter {
            '\\' => match letters.peek().copied() {
                Some(next) if matches!(next, '\\' | ':' | ';' | '?' | '#' | '|') => {
                    target.push(next);
                    letters.next();
                }
                _ => target.push('\\'),
            },
            ';' | '|' => break,
            letter => target.push(letter),
        }
    }
    // `?name` is a bookmark of this document.
    match target.strip_prefix('?') {
        Some(name) => format!("#{}", name.trim_start_matches('#')),
        None => target.trim().to_owned(),
    }
}

/// The columns' widths from the cells' places, spans and widths.
pub fn solve_columns(count: usize, cells: &[(usize, usize, i32)]) -> Vec<i32> {
    let mut widths = vec![0; count];
    for (column, _, width) in cells.iter().filter(|(column, span, _)| *span == 1 && *column < count) {
        widths[*column] = widths[*column].max(*width);
    }
    let mut spans: Vec<_> = cells.iter().filter(|(column, span, _)| *span > 1 && column + span <= count).collect();
    spans.sort_by_key(|(_, span, _)| *span);
    for (column, span, width) in spans {
        let part = &mut widths[*column..column + span];
        let known: i32 = part.iter().sum();
        let open = part.iter().filter(|width| **width == 0).count() as i32;
        if open > 0 && *width > known {
            let share = (width - known) / open;
            for width in part.iter_mut().filter(|width| **width == 0) {
                *width = share;
            }
        }
    }
    let shown: Vec<i32> = widths.iter().copied().filter(|width| *width > 0).collect();
    let usual = if shown.is_empty() { 4252 } else { shown.iter().sum::<i32>() / shown.len() as i32 };
    for width in widths.iter_mut().filter(|width| **width <= 0) {
        *width = usual;
    }
    widths
}
