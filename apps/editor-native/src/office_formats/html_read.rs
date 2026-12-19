//! A web page read into a [`Flow`]: its blocks, letters, tables, lists, links and the pictures
//! kept in it or beside it. Nothing is fetched from the network.
use std::collections::HashMap;
use std::path::Path;

use super::codepage;
use super::flow::*;
use super::html_write::from_base64;
use super::hwpx_read::push_text;

pub const LOST_REMOTE: &str = "인터넷 주소의 그림(내려받지 않습니다)";
pub const LOST_SCRIPT: &str = "스크립트와 양식";

#[derive(Debug)]
enum Node {
    Text(String),
    Element(Element),
}

#[derive(Debug, Default)]
struct Element {
    name: String,
    attributes: HashMap<String, String>,
    children: Vec<Node>,
}

impl Element {
    fn attribute(&self, name: &str) -> Option<&str> {
        self.attributes.get(name).map(String::as_str)
    }

    fn elements(&self) -> impl Iterator<Item = &Element> {
        self.children.iter().filter_map(|node| match node {
            Node::Element(element) => Some(element),
            Node::Text(_) => None,
        })
    }
}

type Declarations = Vec<(String, String)>;

#[derive(Clone)]
struct Look {
    letters: TextLook,
    paragraph: ParagraphLook,
    keep_space: bool,
}

struct Reader<'a> {
    flow: Flow,
    folder: Option<&'a Path>,
    rules: Vec<(u32, String, Declarations)>,
    width: i32,
    notes: HashMap<String, String>,
}

/// Where the blocks of one text area are gathered.
#[derive(Default)]
struct Gathered {
    blocks: Vec<Block>,
    open: Option<FlowParagraph>,
    /// The last letter was a space, so another one adds nothing.
    spaced: bool,
    break_before: bool,
}

/// Reads the page in `bytes`; `folder` is where its pictures may lie.
pub fn read(bytes: &[u8], folder: Option<&Path>) -> Flow {
    let head = String::from_utf8_lossy(&bytes[..bytes.len().min(4096)]).to_ascii_lowercase();
    let declared = head.find("charset=").and_then(|at| {
        let name: String = head[at + 8..].trim_start_matches(['"', '\'', ' ']).chars()
            .take_while(|letter| letter.is_ascii_alphanumeric() || matches!(letter, '-' | '_')).collect();
        codepage::page_of(&name)
    });
    let text = codepage::decode_any(bytes, declared);
    let root = parse(&text);
    let mut reader = Reader { flow: Flow::default(), folder, rules: Vec::new(), width: PageSetup::default().text_width(), notes: HashMap::new() };
    reader.collect(&root);
    let mut look = Look {
        letters: TextLook { font: "맑은 고딕".into(), latin_font: "맑은 고딕".into(), size: 1200, ..TextLook::default() },
        paragraph: ParagraphLook { align: Align::Left, ..ParagraphLook::default() }, keep_space: false,
    };
    let body = find(&root, "body").unwrap_or(&root);
    for (name, value) in reader.declarations(body) {
        reader.apply(&mut look, &name, &value, body.name.as_str());
    }
    look.paragraph = ParagraphLook { align: look.paragraph.align, line: look.paragraph.line, ..ParagraphLook::default() };
    let mut section = FlowSection { page: reader.page(), ..FlowSection::default() };
    reader.width = section.page.text_width();
    let mut gathered = Gathered::default();
    for node in &body.children {
        if let Node::Element(element) = node {
            let list = match element.name.as_str() {
                "header" if element.attribute("data-pages").is_some() => Some(&mut section.headers),
                "footer" if element.attribute("data-pages").is_some() => Some(&mut section.footers),
                _ => None,
            };
            if let Some(list) = list {
                let kind = match element.attribute("data-pages") { Some("even") => PageKind::Even, Some("odd") => PageKind::Odd, _ => PageKind::Both };
                let mut area = Gathered::default();
                reader.children(element, &look, &mut area, None);
                if !list.iter().any(|(known, _)| *known == kind) {
                    list.push((kind, finish(area, &look)));
                }
                continue;
            }
        }
        reader.node(node, &look, &mut gathered, None);
    }
    section.blocks = finish(gathered, &look);
    reader.flow.sections.push(section);
    reader.flow
}

/// The blocks an HTML fragment shows.
fn finish(mut gathered: Gathered, look: &Look) -> Vec<Block> {
    gathered.close();
    if gathered.blocks.is_empty() {
        gathered.blocks.push(Block::Paragraph(FlowParagraph { look: look.letters.clone(), style: look.paragraph.clone(), ..FlowParagraph::default() }));
    }
    gathered.blocks
}

impl Gathered {
    fn close(&mut self) {
        if let Some(mut paragraph) = self.open.take() {
            if paragraph.style.indent < 0 {
                // A page measures a hanging line from the others; Hangul measures from the hanging one.
                paragraph.style.left = (paragraph.style.left + paragraph.style.indent).max(0);
            }
            if let Some(Inline::Text(text, _)) = paragraph.inlines.last_mut()
                && self.spaced
            {
                text.truncate(text.trim_end_matches(' ').len());
            }
            self.blocks.push(Block::Paragraph(paragraph));
        }
        self.spaced = false;
    }

    fn paragraph(&mut self, look: &Look) -> &mut FlowParagraph {
        let page_break = std::mem::take(&mut self.break_before);
        self.open.get_or_insert_with(|| {
            self.spaced = true;
            FlowParagraph { style: look.paragraph.clone(), look: look.letters.clone(), page_break, ..FlowParagraph::default() }
        })
    }
}

// ---- the page's elements ----

const VOID: [&str; 14] = ["area", "base", "br", "col", "embed", "hr", "img", "input", "link", "meta", "param", "source", "track", "wbr"];
const BLOCKS: [&str; 31] = [
    "address", "article", "aside", "blockquote", "center", "dd", "details", "div", "dl", "dt", "fieldset", "figcaption", "figure", "footer",
    "form", "h1", "h2", "h3", "h4", "h5", "h6", "header", "hr", "li", "main", "nav", "ol", "p", "pre", "section", "ul",
];

fn parse(text: &str) -> Element {
    let mut stack = vec![Element::default()];
    let mut rest = text;
    while let Some(at) = rest.find('<') {
        push_characters(&mut stack, &rest[..at]);
        rest = &rest[at..];
        if let Some(after) = rest.strip_prefix("<!--") {
            rest = after.find("-->").map_or("", |end| &after[end + 3..]);
            continue;
        }
        let next = rest[1..].chars().next().unwrap_or(' ');
        if !(next.is_ascii_alphabetic() || matches!(next, '/' | '!' | '?')) {
            push_characters(&mut stack, "<");
            rest = &rest[1..];
            continue;
        }
        let end = tag_end(rest);
        let tag = &rest[1..end];
        rest = rest.get(end + 1..).unwrap_or("");
        if tag.starts_with(['!', '?']) {
            continue;
        }
        if let Some(name) = tag.strip_prefix('/') {
            let name = name.split_whitespace().next().unwrap_or("").to_ascii_lowercase();
            if name == "p" && !stack.iter().any(|open| open.name == "p") {
                continue;
            }
            // A stray end tag must not close a table cell around it.
            let limit = stack.iter().rposition(|open| matches!(open.name.as_str(), "td" | "th" | "table")).unwrap_or(0);
            if let Some(at) = stack.iter().rposition(|open| open.name == name)
                && at > 0 && (at >= limit || matches!(name.as_str(), "table" | "tr" | "td" | "th" | "body" | "html" | "tbody" | "thead" | "tfoot"))
            {
                close_to(&mut stack, at);
            }
            continue;
        }
        let element = read_tag(tag);
        let name = element.name.clone();
        close_implied(&mut stack, &name);
        if VOID.contains(&name.as_str()) || tag.ends_with('/') && !BLOCKS.contains(&name.as_str()) && !matches!(name.as_str(), "a" | "span" | "td" | "table") {
            stack.last_mut().expect("the root stays").children.push(Node::Element(element));
            continue;
        }
        if matches!(name.as_str(), "script" | "style" | "title" | "textarea" | "noscript") {
            let lower = rest.to_ascii_lowercase();
            let end = lower.find(&format!("</{name}")).unwrap_or(rest.len());
            let inside = if name == "title" || name == "textarea" { references(&rest[..end]) } else { rest[..end].to_owned() };
            stack.last_mut().expect("the root stays").children.push(Node::Element(Element { children: vec![Node::Text(inside)], ..element }));
            rest = rest[end..].find('>').map_or("", |close| &rest[end + close + 1..]);
            continue;
        }
        if stack.len() > 400 {
            continue;
        }
        stack.push(element);
    }
    push_characters(&mut stack, rest);
    close_to(&mut stack, 1);
    stack.pop().unwrap_or_default()
}

fn push_characters(stack: &mut [Element], text: &str) {
    if !text.is_empty() && let Some(open) = stack.last_mut() {
        open.children.push(Node::Text(references(text)));
    }
}

fn close_to(stack: &mut Vec<Element>, at: usize) {
    while stack.len() > at.max(1) {
        let Some(closed) = stack.pop() else { return };
        if let Some(parent) = stack.last_mut() {
            parent.children.push(Node::Element(closed));
        }
    }
}

/// Ends the elements HTML lets a page leave open before `name`.
fn close_implied(stack: &mut Vec<Element>, name: &str) {
    let barrier = |stack: &Vec<Element>, stops: &[&str]| stack.iter().rposition(|open| stops.contains(&open.name.as_str())).unwrap_or(0);
    let close = |stack: &mut Vec<Element>, wanted: &[&str], stops: &[&str]| {
        let limit = barrier(stack, stops);
        if let Some(at) = stack.iter().rposition(|open| wanted.contains(&open.name.as_str()))
            && at > limit
        {
            close_to(stack, at);
        }
    };
    match name {
        "li" => close(stack, &["li"], &["ul", "ol", "table"]),
        "dt" | "dd" => close(stack, &["dt", "dd"], &["dl", "table"]),
        "option" => close(stack, &["option"], &["select"]),
        "tr" => close(stack, &["tr"], &["table"]),
        "td" | "th" => close(stack, &["td", "th"], &["table", "tr"]),
        "tbody" | "thead" | "tfoot" => close(stack, &["tbody", "thead", "tfoot"], &["table"]),
        _ => {}
    }
    if BLOCKS.contains(&name) || name == "table" {
        close(stack, &["p"], &["td", "th", "table", "li", "div"]);
    }
}

/// The `>` that ends the tag at the start of `text`, quoted values passed over.
fn tag_end(text: &str) -> usize {
    let mut quote = None;
    for (at, letter) in text.char_indices().skip(1) {
        match (quote, letter) {
            (None, '>') => return at,
            (None, '"' | '\'') if text[..at].trim_end().ends_with('=') => quote = Some(letter),
            (Some(open), letter) if open == letter => quote = None,
            _ => {}
        }
    }
    text.find('>').unwrap_or(text.len())
}

fn read_tag(tag: &str) -> Element {
    let name: String = tag.chars().take_while(|letter| !letter.is_whitespace() && *letter != '/').collect();
    let mut element = Element { name: name.to_ascii_lowercase(), ..Element::default() };
    let mut rest = &tag[name.len()..];
    loop {
        rest = rest.trim_start_matches(|letter: char| letter.is_whitespace() || letter == '/');
        if rest.is_empty() {
            return element;
        }
        let end = rest.find(|letter: char| letter.is_whitespace() || matches!(letter, '=' | '/')).unwrap_or(rest.len());
        let name = rest[..end.max(1).min(rest.len())].to_ascii_lowercase();
        rest = rest.get(end..).unwrap_or("").trim_start();
        let mut value = "";
        if let Some(after) = rest.strip_prefix('=') {
            let after = after.trim_start();
            let quote = after.chars().next().filter(|letter| matches!(letter, '"' | '\''));
            match quote {
                Some(quote) => {
                    let inside = &after[1..];
                    let close = inside.find(quote).unwrap_or(inside.len());
                    value = &inside[..close];
                    rest = inside.get(close + 1..).unwrap_or("");
                }
                None => {
                    let close = after.find(char::is_whitespace).unwrap_or(after.len());
                    value = &after[..close];
                    rest = &after[close..];
                }
            }
        } else if end == 0 {
            rest = rest.get(1..).unwrap_or("");
        }
        element.attributes.entry(name).or_insert_with(|| references(value));
    }
}

/// `text` with its character references read.
pub fn references(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find('&') {
        out.push_str(&rest[..at]);
        let after = &rest[at + 1..];
        let length = after.bytes().take(12).take_while(|byte| byte.is_ascii_alphanumeric() || *byte == b'#').count();
        let name = &after[..length];
        let letter = if let Some(number) = name.strip_prefix('#') {
            number.strip_prefix(['x', 'X']).map_or_else(|| number.parse().ok(), |hex| u32::from_str_radix(hex, 16).ok()).and_then(char::from_u32)
        } else {
            named(name)
        };
        match letter {
            Some(letter) => {
                out.push(letter);
                rest = after[length..].strip_prefix(';').unwrap_or(&after[length..]);
            }
            None => {
                out.push('&');
                rest = after;
            }
        }
    }
    out.push_str(rest);
    out
}

fn named(name: &str) -> Option<char> {
    Some(match name {
        "amp" => '&', "lt" => '<', "gt" => '>', "quot" => '"', "apos" => '\'', "nbsp" => '\u{A0}', "ensp" => '\u{2002}', "emsp" => '\u{2003}',
        "thinsp" => '\u{2009}', "shy" => '\u{AD}', "copy" => '©', "reg" => '®', "trade" => '™', "deg" => '°', "plusmn" => '±', "times" => '×',
        "divide" => '÷', "middot" => '·', "bull" => '•', "hellip" => '…', "ndash" => '–', "mdash" => '—', "lsquo" => '‘', "rsquo" => '’',
        "ldquo" => '“', "rdquo" => '”', "laquo" => '«', "raquo" => '»', "sect" => '§', "para" => '¶', "cent" => '¢', "pound" => '£', "yen" => '¥',
        "euro" => '€', "larr" => '←', "uarr" => '↑', "rarr" => '→', "darr" => '↓', "harr" => '↔', "rArr" => '⇒', "hArr" => '⇔', "le" => '≤',
        "ge" => '≥', "ne" => '≠', "infin" => '∞', "sum" => '∑', "radic" => '√', "micro" => 'µ', "frac12" => '½', "frac14" => '¼', "frac34" => '¾',
        "sup1" => '¹', "sup2" => '²', "sup3" => '³', "alpha" => 'α', "beta" => 'β', "gamma" => 'γ', "delta" => 'δ', "pi" => 'π', "Omega" => 'Ω',
        "spades" => '♠', "clubs" => '♣', "hearts" => '♥', "diams" => '♦', "iexcl" => '¡', "iquest" => '¿',
        _ => return None,
    })
}

fn find<'a>(element: &'a Element, name: &str) -> Option<&'a Element> {
    element.elements().find(|child| child.name == name).or_else(|| element.elements().find_map(|child| find(child, name)))
}

fn plain(element: &Element) -> String {
    element.children.iter().map(|node| match node {
        Node::Text(text) => text.clone(),
        Node::Element(element) => plain(element),
    }).collect()
}

// ---- style sheets ----

fn declarations(text: &str) -> Declarations {
    let mut found = Vec::new();
    let mut start = 0;
    let (mut quote, mut depth) = (None, 0);
    for (at, letter) in text.char_indices().chain([(text.len(), ';')]) {
        match (quote, letter) {
            (Some(open), letter) if open == letter => quote = None,
            (Some(_), _) if at < text.len() => {}
            (None, '"' | '\'') => quote = Some(letter),
            (None, '(') => depth += 1,
            (None, ')') => depth -= 1,
            (_, ';') if depth <= 0 || at == text.len() => {
                if let Some((name, value)) = text[start..at].split_once(':') {
                    let value = value.trim().trim_end_matches("!important").trim();
                    found.push((name.trim().to_ascii_lowercase(), value.replace(", ", ",")));
                }
                start = (at + 1).min(text.len());
            }
            _ => {}
        }
    }
    found
}

impl Reader<'_> {
    /// The title, the style sheets and the notes at the page's end.
    fn collect(&mut self, element: &Element) {
        for child in element.elements() {
            match child.name.as_str() {
                "title" => self.flow.title = plain(child).split_whitespace().collect::<Vec<_>>().join(" "),
                "style" => self.sheet(&plain(child)),
                "script" | "form" => { self.flow.losses.insert(LOST_SCRIPT); }
                "section" if child.attribute("class") == Some("notes") => {
                    for note in child.elements() {
                        if let Some(id) = note.attribute("id") {
                            let text = plain(note);
                            let text = text.trim_start().split_once(')').map_or(text.as_str(), |(_, rest)| rest);
                            self.notes.insert(id.to_owned(), text.trim().to_owned());
                        }
                    }
                }
                _ => self.collect(child),
            }
        }
    }

    fn sheet(&mut self, text: &str) {
        let mut plain = String::new();
        let mut rest = text;
        while let Some(at) = rest.find("/*") {
            plain.push_str(&rest[..at]);
            rest = rest[at + 2..].find("*/").map_or("", |end| &rest[at + end + 4..]);
        }
        plain.push_str(rest);
        let plain = plain.replace("<!--", "").replace("-->", "");
        let mut rest = plain.as_str();
        while let Some(open) = rest.find('{') {
            let selectors = rest[..open].rsplit(['}', ';']).next().unwrap_or("").trim();
            // A block inside an @media block is read as the outer one's end is passed over.
            let Some(close) = rest[open..].find('}') else { break };
            if selectors.starts_with("@media") || selectors.starts_with("@supports") {
                rest = &rest[open + 1..];
                continue;
            }
            let list = declarations(&rest[open + 1..open + close]);
            for selector in selectors.split(',').map(str::trim) {
                let simple = !selector.is_empty() && !selector.contains([' ', '>', '+', '~', '[', '*']) && !selector.contains(':');
                if simple || selector.starts_with("@page") {
                    let weight = selector.matches('#').count() * 100 + selector.matches('.').count() * 10 + usize::from(!selector.starts_with(['.', '#']));
                    self.rules.push((weight as u32, selector.to_ascii_lowercase(), list.clone()));
                }
            }
            rest = &rest[open + close + 1..];
        }
        self.rules.sort_by_key(|(weight, ..)| *weight);
    }

    fn declarations(&self, element: &Element) -> Declarations {
        let classes: Vec<String> = element.attribute("class").unwrap_or_default().split_whitespace().map(str::to_ascii_lowercase).collect();
        let id = element.attribute("id").unwrap_or_default().to_ascii_lowercase();
        let mut found = Vec::new();
        for (_, selector, list) in &self.rules {
            if selector.starts_with('@') {
                continue;
            }
            let name_end = selector.find(['.', '#']).unwrap_or(selector.len());
            let name = &selector[..name_end];
            let mut fits = name.is_empty() || name == element.name;
            let mut rest = &selector[name_end..];
            while fits && !rest.is_empty() {
                let end = rest[1..].find(['.', '#']).map_or(rest.len(), |at| at + 1);
                let wanted = &rest[1..end];
                fits = if rest.starts_with('.') { classes.iter().any(|class| class == wanted) } else { id == wanted };
                rest = &rest[end..];
            }
            if fits {
                found.extend(list.iter().cloned());
            }
        }
        found.extend(declarations(element.attribute("style").unwrap_or_default()));
        found
    }

    fn page(&self) -> PageSetup {
        let mut page = PageSetup::default();
        for (_, selector, list) in &self.rules {
            if !selector.starts_with("@page") {
                continue;
            }
            for (name, value) in list {
                let lengths: Vec<i32> = value.split_whitespace().filter_map(|part| length(part, 1000, page.width)).collect();
                match (name.as_str(), lengths.as_slice()) {
                    ("size", [width, height]) if *width > 7200 && *height > 7200 => (page.width, page.height) = (*width, *height),
                    ("size", _) => {
                        if value.contains("landscape") {
                            std::mem::swap(&mut page.width, &mut page.height);
                        }
                    }
                    ("margin", sides) if !sides.is_empty() => {
                        let side = |index: usize| sides[match (sides.len(), index) { (1, _) => 0, (2, index) => index % 2, (3, 3) => 1, (_, index) => index }];
                        (page.top, page.right, page.bottom, page.left) = (side(0), side(1), side(2), side(3));
                        page.header = page.top / 2;
                        page.footer = page.bottom / 2;
                    }
                    _ => {}
                }
            }
        }
        if page.left + page.right > page.width * 8 / 10 {
            (page.left, page.right) = (page.width / 10, page.width / 10);
        }
        page
    }

    fn apply(&self, look: &mut Look, name: &str, value: &str, tag: &str) {
        let lower = value.to_ascii_lowercase();
        let size = look.letters.size;
        let room = |value: &str| length(value, size, self.width);
        match name {
            "font-family" | "mso-fareast-font-family" => {
                if let Some(family) = family(value) {
                    if name == "font-family" {
                        look.letters.latin_font.clone_from(&family);
                        // A second family that can show Hangul is the Hangul font.
                        let hangul = value.split(',').filter_map(self::family).find(|name| name.chars().any(|letter| !letter.is_ascii()));
                        look.letters.font = hangul.unwrap_or(family);
                    } else {
                        look.letters.font = family;
                    }
                }
            }
            "font-size" => {
                let named = match lower.as_str() {
                    "xx-small" => Some(700), "x-small" => Some(750), "small" => Some(1000), "medium" => Some(1200), "large" => Some(1350),
                    "x-large" => Some(1800), "xx-large" => Some(2400), "smaller" => Some(size * 5 / 6), "larger" => Some(size * 6 / 5), _ => None,
                };
                if let Some(size) = named.or_else(|| length(value, size, size)) {
                    look.letters.size = size.clamp(100, 40_960);
                }
            }
            "font-weight" => look.letters.bold = matches!(lower.as_str(), "bold" | "bolder") || lower.parse::<i32>().is_ok_and(|weight| weight >= 600),
            "font-style" => look.letters.italic = matches!(lower.as_str(), "italic" | "oblique"),
            "color" => if let Some(color) = color(&lower) { look.letters.color = color; },
            "background-color" | "background" => {
                if let Some(color) = lower.split_whitespace().find_map(color) {
                    if matches!(tag, "span" | "a" | "font" | "b" | "i" | "u" | "s" | "em" | "strong" | "mark") {
                        look.letters.shade = Some(color);
                    } else if !matches!(tag, "table" | "tr" | "td" | "th" | "body" | "html") {
                        look.paragraph.fill = Some(color);
                    }
                }
            }
            "text-decoration" | "text-decoration-line" => {
                if lower.contains("none") {
                    (look.letters.underline, look.letters.strike) = (Underline::None, false);
                }
                if lower.contains("underline") {
                    look.letters.underline = if lower.contains("double") { Underline::Double } else if lower.contains("dotted") { Underline::Dotted }
                        else if lower.contains("dashed") { Underline::Dashed } else if lower.contains("wavy") { Underline::Wave } else { Underline::Single };
                    look.letters.underline_color = lower.split_whitespace().find_map(color);
                }
                look.letters.strike |= lower.contains("line-through");
            }
            "vertical-align" if tag != "td" && tag != "th" && tag != "tr" && tag != "img" => match lower.as_str() {
                "super" => (look.letters.superscript, look.letters.size) = (true, look.letters.size * 3 / 2),
                "sub" => (look.letters.subscript, look.letters.size) = (true, look.letters.size * 3 / 2),
                _ => {}
            },
            "letter-spacing" => if let Some(gap) = room(value) { look.letters.spacing = (gap * 100 / size.max(1)).clamp(-50, 50); },
            "font-stretch" => if let Some(ratio) = lower.strip_suffix('%').and_then(|value| value.parse::<i32>().ok()) { look.letters.ratio = ratio.clamp(50, 200); },
            "text-align" => look.paragraph.align = match lower.as_str() {
                "center" => Align::Center, "right" | "end" => Align::Right, "justify" => Align::Justify, _ => Align::Left,
            },
            "text-indent" => if let Some(value) = room(value) { look.paragraph.indent = value; },
            "line-height" => {
                if let Ok(times) = lower.parse::<f64>() {
                    look.paragraph.line = LineSpacing::Percent((times * 100.0).round() as i32);
                } else if let Some(percent) = lower.strip_suffix('%').and_then(|value| value.trim().parse::<f64>().ok()) {
                    look.paragraph.line = LineSpacing::Percent(percent.round() as i32);
                } else if let Some(height) = room(value) {
                    look.paragraph.line = LineSpacing::Fixed(height);
                }
            }
            "margin" => {
                let sides: Vec<Option<i32>> = value.split_whitespace().map(room).collect();
                let side = |index: usize| sides.get(match (sides.len(), index) {
                    (1, _) => 0, (2, index) => index % 2, (3, 3) => 1, (_, index) => index,
                }).copied().flatten();
                if let Some(value) = side(0) { look.paragraph.before = value.max(0); }
                if let Some(value) = side(1) { look.paragraph.right = value.max(0); }
                if let Some(value) = side(2) { look.paragraph.after = value.max(0); }
                if let Some(value) = side(3) { look.paragraph.left += value.max(0); }
            }
            "margin-left" | "padding-left" if !matches!(tag, "table" | "td" | "th" | "ol" | "ul") =>
                if let Some(value) = room(value) { look.paragraph.left += value; },
            "margin-right" if tag != "table" => if let Some(value) = room(value) { look.paragraph.right = value.max(0); },
            "margin-top" => if let Some(value) = room(value) { look.paragraph.before = value.max(0); },
            "margin-bottom" => if let Some(value) = room(value) { look.paragraph.after = value.max(0); },
            "white-space" => look.keep_space = lower.starts_with("pre") || lower == "break-spaces",
            "border" | "border-left" | "border-right" | "border-top" | "border-bottom" if !matches!(tag, "table" | "tr" | "td" | "th" | "img" | "span" | "a") => {
                set_border(&mut look.paragraph.borders, name, &lower, size);
            }
            _ => {}
        }
    }

    // ---- the walk ----

    fn node(&mut self, node: &Node, look: &Look, gathered: &mut Gathered, list: Option<(usize, u8)>) {
        match node {
            Node::Text(text) => self.text(text, look, gathered),
            Node::Element(element) => self.element(element, look, gathered, list),
        }
    }

    fn children(&mut self, element: &Element, look: &Look, gathered: &mut Gathered, list: Option<(usize, u8)>) {
        for node in &element.children {
            self.node(node, look, gathered, list);
        }
    }

    fn text(&mut self, text: &str, look: &Look, gathered: &mut Gathered) {
        if look.keep_space {
            for (index, line) in text.replace("\r\n", "\n").split('\n').enumerate() {
                if index > 0 {
                    gathered.paragraph(look).inlines.push(Inline::LineBreak(look.letters.clone()));
                }
                for (index, part) in line.split('\t').enumerate() {
                    if index > 0 {
                        gathered.paragraph(look).inlines.push(Inline::Tab(look.letters.clone()));
                    }
                    if !part.is_empty() {
                        push_text(&mut gathered.paragraph(look).inlines, part, look.letters.clone());
                        gathered.spaced = false;
                    }
                }
            }
            return;
        }
        let mut shown = String::new();
        let mut spaced = gathered.open.is_none() || gathered.spaced;
        for letter in text.chars() {
            if matches!(letter, ' ' | '\t' | '\n' | '\r' | '\u{C}') {
                if !spaced {
                    shown.push(' ');
                }
                spaced = true;
            } else {
                shown.push(letter);
                spaced = false;
            }
        }
        if !shown.is_empty() {
            push_text(&mut gathered.paragraph(look).inlines, &shown, look.letters.clone());
            gathered.spaced = spaced;
        }
    }

    fn element(&mut self, element: &Element, look: &Look, gathered: &mut Gathered, list: Option<(usize, u8)>) {
        let tag = element.name.as_str();
        if matches!(tag, "head" | "script" | "style" | "title" | "noscript" | "template" | "select" | "textarea" | "object" | "iframe" | "svg" | "colgroup")
            || (tag == "section" && element.attribute("class") == Some("notes"))
        {
            return;
        }
        let list_of_styles = self.declarations(element);
        if list_of_styles.iter().any(|(name, value)| name == "display" && value == "none" || name == "mso-hide" && value == "all") {
            return;
        }
        let block = BLOCKS.contains(&tag);
        let mut look = look.clone();
        if block {
            // Only a list and a quotation pass their room on to what is inside them.
            let kept = look.paragraph.clone();
            look.paragraph = ParagraphLook { align: kept.align, left: kept.left, line: kept.line, ..ParagraphLook::default() };
        }
        self.presentation(element, &mut look);
        for (name, value) in &list_of_styles {
            self.apply(&mut look, name, value, tag);
            if (name == "page-break-before" || name == "break-before") && matches!(value.as_str(), "always" | "page") {
                gathered.close();
                gathered.break_before = true;
            }
        }
        match tag {
            "br" => {
                let breaks_page = list_of_styles.iter().any(|(name, value)| name == "page-break-before" && value == "always");
                if breaks_page {
                    return;
                }
                let only = element.attribute("clear").is_none();
                gathered.paragraph(&look).inlines.push(Inline::LineBreak(look.letters.clone()));
                gathered.spaced = only;
            }
            "hr" => {
                gathered.close();
                let mut style = look.paragraph.clone();
                style.borders[3] = Edge::solid(12, 0x80_8080);
                gathered.blocks.push(Block::Paragraph(FlowParagraph {
                    style, look: TextLook { size: 400, ..TextLook::default() }, ..FlowParagraph::default()
                }));
            }
            "img" => self.picture(element, &list_of_styles, &look, gathered),
            "input" | "button" => { self.flow.losses.insert(LOST_SCRIPT); }
            "table" => {
                gathered.close();
                let table = self.table(element, &list_of_styles, &look);
                if std::mem::take(&mut gathered.break_before) {
                    gathered.blocks.push(Block::Paragraph(super::hwpx_read::page_break_paragraph()));
                }
                gathered.blocks.push(Block::Table(table));
            }
            "a" => self.link(element, &look, gathered, list),
            "ul" | "ol" | "menu" | "dir" => {
                gathered.close();
                let level = list.map_or(0, |(_, level)| level + 1).min(6);
                let definition = self.list_definition(tag == "ol", element, &list_of_styles, level);
                let index = match list {
                    // A nested list is a deeper level of the list it stands in.
                    Some((index, _)) => {
                        let levels = &mut self.flow.lists[index].levels;
                        if levels.len() <= usize::from(level) { levels.push(definition); } else { levels[usize::from(level)] = definition; }
                        index
                    }
                    None => {
                        self.flow.lists.push(ListDefinition { levels: vec![definition] });
                        self.flow.lists.len() - 1
                    }
                };
                look.paragraph.left += 1800;
                self.list_items(element, &look, gathered, (index, level));
                gathered.close();
            }
            _ if block => {
                gathered.close();
                if tag.len() == 2 && tag.starts_with('h') && let Some(level) = tag[1..].parse::<u8>().ok().filter(|level| (1..=6).contains(level)) {
                    gathered.paragraph(&look).outline = Some(level - 1);
                }
                let held_nothing = element.children.iter().all(|node| matches!(node, Node::Text(text) if text.trim().is_empty() && !text.contains('\u{A0}')));
                if held_nothing && tag == "p" {
                    gathered.paragraph(&look);
                }
                self.children(element, &look, gathered, list);
                // A line break that ends a block shows nothing.
                if let Some(open) = &mut gathered.open
                    && matches!(open.inlines.last(), Some(Inline::LineBreak(_)))
                {
                    open.inlines.pop();
                }
                gathered.close();
            }
            _ => self.children(element, &look, gathered, list),
        }
    }

    /// What tags and old attributes say about the look.
    fn presentation(&self, element: &Element, look: &mut Look) {
        match element.name.as_str() {
            "b" | "strong" | "th" => look.letters.bold = true,
            "i" | "em" | "cite" | "dfn" | "var" | "address" => look.letters.italic = true,
            "u" | "ins" => look.letters.underline = Underline::Single,
            "s" | "strike" | "del" => look.letters.strike = true,
            "sup" => look.letters.superscript = true,
            "sub" => look.letters.subscript = true,
            "mark" => look.letters.shade = Some(0xFF_FF00),
            "small" => look.letters.size = look.letters.size * 5 / 6,
            "big" => look.letters.size = look.letters.size * 6 / 5,
            "code" | "tt" | "kbd" | "samp" => (look.letters.font, look.letters.latin_font) = ("굴림체".into(), "Consolas".into()),
            "pre" => {
                (look.letters.font, look.letters.latin_font) = ("굴림체".into(), "Consolas".into());
                look.keep_space = true;
            }
            "center" => look.paragraph.align = Align::Center,
            "blockquote" | "dd" => look.paragraph.left += 3000,
            "p" => (look.paragraph.before, look.paragraph.after) = (0, look.letters.size * 4 / 5),
            name @ ("h1" | "h2" | "h3" | "h4" | "h5" | "h6") => {
                look.letters.bold = true;
                look.letters.size = match name { "h1" => 2400, "h2" => 1800, "h3" => 1400, "h4" => 1200, "h5" => 1000, _ => 800 };
                (look.paragraph.before, look.paragraph.after) = (look.letters.size * 2 / 3, look.letters.size * 2 / 3);
                look.paragraph.keep_with_next = true;
            }
            "font" => {
                if let Some(face) = element.attribute("face").and_then(family) {
                    (look.letters.font, look.letters.latin_font) = (face.clone(), face);
                }
                if let Some(color) = element.attribute("color").and_then(color) {
                    look.letters.color = color;
                }
                if let Some(size) = element.attribute("size") {
                    let number = size.trim().trim_start_matches('+').parse::<i32>().unwrap_or(3);
                    let step = if size.trim().starts_with(['+', '-']) { 3 + number } else { number };
                    look.letters.size = [750, 1000, 1200, 1350, 1800, 2400, 3600][(step.clamp(1, 7) - 1) as usize];
                }
            }
            _ => {}
        }
        if let Some(align) = element.attribute("align").filter(|_| !matches!(element.name.as_str(), "table" | "img")) {
            look.paragraph.align = match align.to_ascii_lowercase().as_str() {
                "center" | "middle" => Align::Center, "right" => Align::Right, "justify" => Align::Justify, _ => Align::Left,
            };
        }
    }

    fn link(&mut self, element: &Element, look: &Look, gathered: &mut Gathered, list: Option<(usize, u8)>) {
        let href = element.attribute("href").unwrap_or_default().trim().to_owned();
        if let Some(note) = href.strip_prefix('#').and_then(|id| self.notes.get(id)).cloned() {
            let small = TextLook { size: 900, superscript: false, ..look.letters.clone() };
            let end = href.starts_with("#en");
            let paragraph = FlowParagraph { inlines: vec![Inline::Text(note, small.clone())], look: small, ..FlowParagraph::default() };
            gathered.paragraph(look).inlines.push(Inline::Note { end, blocks: vec![Block::Paragraph(paragraph)], look: look.letters.clone() });
            return;
        }
        if let Some(name) = element.attribute("name").or(element.attribute("id")).filter(|name| !name.is_empty()) {
            let name = name.to_owned();
            gathered.paragraph(look).inlines.push(Inline::Bookmark(name));
        }
        let safe = !href.is_empty() && !href.to_ascii_lowercase().starts_with("javascript:");
        if safe {
            let mut look = look.clone();
            let styled = self.declarations(element);
            if !styled.iter().any(|(name, _)| name == "color") {
                look.letters.color = 0x00_00FF;
            }
            if !styled.iter().any(|(name, _)| name.starts_with("text-decoration")) {
                look.letters.underline = Underline::Single;
            }
            gathered.paragraph(&look).inlines.push(Inline::LinkStart(href));
            self.children(element, &look, gathered, list);
            if let Some(open) = &mut gathered.open {
                open.inlines.push(Inline::LinkEnd);
            }
        } else {
            self.children(element, look, gathered, list);
        }
    }

    fn list_definition(&self, ordered: bool, element: &Element, styles: &Declarations, level: u8) -> ListLevel {
        let style = styles.iter().rev().find(|(name, _)| name == "list-style-type" || name == "list-style").map(|(_, value)| value.to_ascii_lowercase());
        let kind = style.or_else(|| element.attribute("type").map(str::to_owned)).unwrap_or_default();
        let place = level + 1;
        if ordered {
            let format = match kind.split_whitespace().next().unwrap_or_default() {
                "upper-roman" | "I" => "ROMAN_CAPITAL", "lower-roman" | "i" => "ROMAN_SMALL",
                "upper-alpha" | "upper-latin" | "A" => "LATIN_CAPITAL", "lower-alpha" | "lower-latin" | "a" => "LATIN_SMALL",
                "hangul" => "HANGUL_SYLLABLE", "hangul-consonant" => "HANGUL_JAMO", "cjk-ideographic" => "IDEOGRAPH", _ => "DIGIT",
            };
            let start = element.attribute("start").and_then(|start| start.parse().ok()).unwrap_or(1);
            return ListLevel::number(format, &format!("^{place}."), start);
        }
        ListLevel::bullet(match kind.split_whitespace().next().unwrap_or_default() {
            "circle" => '○', "square" => '■', "disc" => '●', _ => ['●', '○', '■'][usize::from(level.min(2))],
        })
    }

    fn list_items(&mut self, element: &Element, look: &Look, gathered: &mut Gathered, list: (usize, u8)) {
        let mut number = self.flow.lists[list.0].level(list.1).map_or(1, |level| level.start);
        for child in element.elements() {
            if child.name != "li" {
                self.element(child, look, gathered, Some(list));
                continue;
            }
            gathered.close();
            let styles = self.declarations(child);
            let mut own = look.clone();
            self.presentation(child, &mut own);
            for (name, value) in &styles {
                self.apply(&mut own, name, value, "li");
            }
            if let Some(value) = child.attribute("value").and_then(|value| value.parse().ok()) {
                number = value;
            }
            // Jueony's own pages keep each item's mark as a string.
            let marked = styles.iter().find(|(name, _)| name == "list-style-type")
                .and_then(|(_, value)| Some(value.trim().strip_prefix(['"', '\''])?.trim_end_matches(['"', '\'']).trim().to_owned()));
            if let Some(mark) = marked.filter(|mark| !mark.is_empty()) {
                self.learn_mark(list, &mark, number);
            }
            let definition = self.flow.lists[list.0].clone();
            let marker = match definition.level(list.1) {
                Some(ListLevel { bullet: Some(mark), .. }) => mark.to_string(),
                Some(level) => level.pattern.replace(&format!("^{}", list.1 + 1), &number_text(&level.format, number)),
                None => String::new(),
            };
            own.paragraph.indent = 0;
            own.paragraph.left = (own.paragraph.left - 1800).max(0);
            let first = gathered.blocks.len();
            gathered.paragraph(&own).list = Some(ListMark { list: list.0, level: list.1, marker, number });
            self.children(child, &own, gathered, Some(list));
            gathered.close();
            // What follows the first paragraph of an item lines up with its text.
            for block in gathered.blocks.iter_mut().skip(first + 1) {
                if let Block::Paragraph(paragraph) = block && paragraph.list.is_none() {
                    paragraph.style.left = paragraph.style.left.max(own.paragraph.left + 1000);
                }
            }
            number = number.saturating_add(1);
        }
    }

    /// Takes a list level's pattern from an item's own mark: "(3)" for the third is "(^1)".
    fn learn_mark(&mut self, (list, level): (usize, u8), mark: &str, number: u32) {
        const FORMATS: [&str; 12] = [
            "DIGIT", "HANGUL_SYLLABLE", "LATIN_CAPITAL", "LATIN_SMALL", "ROMAN_CAPITAL", "ROMAN_SMALL", "CIRCLED_DIGIT", "HANGUL_JAMO",
            "CIRCLED_HANGUL_SYLLABLE", "CIRCLED_HANGUL_JAMO", "CIRCLED_LATIN_SMALL", "IDEOGRAPH",
        ];
        let Some(definition) = self.flow.lists[list].levels.get_mut(usize::from(level)) else { return };
        if definition.bullet.is_some() {
            definition.bullet = mark.chars().next();
            return;
        }
        if !definition.pattern.starts_with('^') || definition.format != "DIGIT" {
            return;
        }
        for format in FORMATS {
            let shown = number_text(format, number);
            if let Some(at) = mark.rfind(&shown) {
                definition.format = format.into();
                definition.pattern = format!("{}^{}{}", &mark[..at], level + 1, &mark[at + shown.len()..]);
                return;
            }
        }
    }

    fn picture(&mut self, element: &Element, styles: &Declarations, look: &Look, gathered: &mut Gathered) {
        let source = element.attribute("src").unwrap_or_default();
        let data = if let Some(rest) = source.strip_prefix("data:") {
            rest.split_once(";base64,").and_then(|(_, data)| from_base64(data))
        } else if source.contains("://") && !source.to_ascii_lowercase().starts_with("file:") || source.starts_with("//") {
            None
        } else {
            self.beside(source)
        };
        let description = element.attribute("alt").unwrap_or_default().to_owned();
        let Some((data, extension)) = data.and_then(|data| {
            let extension = image_extension(&data)?;
            if extension == "webp" { super::images::to_png(&data, "webp").map(|data| (data, "png")) } else { Some((data, extension)) }
        }) else {
            if !source.is_empty() {
                self.flow.losses.insert(LOST_REMOTE);
            }
            push_text(&mut gathered.paragraph(look).inlines, &description, look.letters.clone());
            return;
        };
        let natural = natural_size(image_size(&data).unwrap_or((320, 240)), self.width);
        let style = |wanted: &str| styles.iter().rev().find(|(name, _)| name == wanted).map(|(_, value)| value.as_str());
        let given = |name: &str| style(name).and_then(|value| length(value, look.letters.size, self.width))
            .or_else(|| element.attribute(name).and_then(|value| length(&dimension(value), 1000, self.width))).filter(|size| *size > 0);
        let (mut width, mut height) = match (given("width"), given("height")) {
            (Some(width), Some(height)) => (width, height),
            (Some(width), None) => (width, (i64::from(natural.1) * i64::from(width) / i64::from(natural.0.max(1))) as i32),
            (None, Some(height)) => ((i64::from(natural.0) * i64::from(height) / i64::from(natural.1.max(1))) as i32, height),
            _ => natural,
        };
        if width > self.width {
            height = (i64::from(height) * i64::from(self.width) / i64::from(width)) as i32;
            width = self.width;
        }
        let side = style("float").or(element.attribute("align")).map(str::to_ascii_lowercase);
        let place = match side.as_deref() {
            Some("left") => Some(0),
            Some("right") => Some(self.width - width),
            _ => None,
        }.map(|x| PicturePlace { x, y: 0, from_paper: false, wrap: Wrap::Square });
        let image = self.flow.add_image(data, extension);
        gathered.paragraph(look).inlines.push(Inline::Picture(FlowPicture { image, width, height, description, place, ..FlowPicture::default() }));
        gathered.spaced = false;
    }

    /// A picture file the page names, in the page's own folder or under it.
    fn beside(&self, source: &str) -> Option<Vec<u8>> {
        let folder = self.folder?;
        let path = source.split(['?', '#']).next()?;
        let mut bytes = Vec::new();
        let mut rest = path.bytes();
        while let Some(byte) = rest.next() {
            let pair = (byte == b'%').then(|| {
                let mut ahead = rest.clone();
                let digits = [ahead.next()?, ahead.next()?];
                u8::from_str_radix(std::str::from_utf8(&digits).ok()?, 16).ok().map(|value| (value, ahead))
            }).flatten();
            match pair {
                Some((value, ahead)) => {
                    bytes.push(value);
                    rest = ahead;
                }
                None => bytes.push(byte),
            }
        }
        let name = String::from_utf8(bytes).ok()?;
        let relative = Path::new(name.trim_start_matches("./"));
        // Only a plain path below the page: a page must not pull in other files of the computer.
        if relative.components().any(|part| !matches!(part, std::path::Component::Normal(_))) {
            return None;
        }
        let file = folder.join(relative);
        let size = std::fs::metadata(&file).ok().filter(|data| data.is_file())?.len();
        (size <= 64 * 1024 * 1024).then(|| std::fs::read(file).ok()).flatten()
    }

    fn table(&mut self, element: &Element, styles: &Declarations, look: &Look) -> FlowTable {
        let mut rows: Vec<(&Element, bool)> = Vec::new();
        let mut widths: Vec<Option<i32>> = Vec::new();
        let mut table = FlowTable { page_break: true, ..FlowTable::default() };
        fn gather<'a>(element: &'a Element, head: bool, rows: &mut Vec<(&'a Element, bool)>) {
            for child in element.elements() {
                match child.name.as_str() {
                    "tr" => rows.push((child, head)),
                    "thead" => gather(child, true, rows),
                    "tbody" | "tfoot" => gather(child, false, rows),
                    _ => {}
                }
            }
        }
        gather(element, false, &mut rows);
        let outer = self.width;
        let style = |styles: &Declarations, wanted: &str| styles.iter().rev().find(|(name, _)| name == wanted).map(|(_, value)| value.clone());
        for child in element.elements() {
            if child.name == "caption" {
                let mut area = Gathered::default();
                self.children(child, look, &mut area, None);
                table.caption = finish(area, look);
                table.caption_above = style(&self.declarations(child), "caption-side").is_none_or(|side| side != "bottom");
            }
            let columns: Vec<&Element> = match child.name.as_str() {
                "colgroup" => child.elements().filter(|child| child.name == "col").collect(),
                "col" => vec![child],
                _ => continue,
            };
            for column in columns {
                let width = style(&self.declarations(column), "width").or_else(|| column.attribute("width").map(dimension))
                    .and_then(|value| length(&value, 1000, outer)).filter(|width| *width > 0);
                let span = column.attribute("span").and_then(|span| span.parse::<usize>().ok()).unwrap_or(1).clamp(1, 1000);
                widths.extend(std::iter::repeat_n(width, span));
            }
        }
        let wanted = style(styles, "width").or_else(|| element.attribute("width").map(dimension)).and_then(|value| length(&value, 1000, outer))
            .filter(|width| *width > 0).map(|width| width.min(outer));
        let border = element.attribute("border").map(|border| border.trim().parse::<i32>().unwrap_or(1)).filter(|border| *border > 0);
        let padding = element.attribute("cellpadding").and_then(|value| length(&dimension(value), 1000, outer));
        let side = styles.iter().find(|(name, value)| name == "margin" && value.contains("auto"));
        let auto = |name: &str| style(styles, name).is_some_and(|value| value == "auto");
        table.align = match element.attribute("align").map(str::to_ascii_lowercase).as_deref() {
            Some("center") => Align::Center,
            Some("right") => Align::Right,
            _ if side.is_some() || (auto("margin-left") && auto("margin-right")) => Align::Center,
            _ if auto("margin-left") => Align::Right,
            _ => Align::Left,
        };

        // Where each cell lands, rows reached down by rowspans included.
        let mut taken: std::collections::HashSet<(u16, u16)> = std::collections::HashSet::new();
        let mut cells: Vec<(&Element, Declarations, FlowCell)> = Vec::new();
        for (row, (element, head)) in rows.iter().enumerate().take(5000) {
            let row = row as u16;
            let row_styles = self.declarations(element);
            let row_fill = style(&row_styles, "background-color").or_else(|| style(&row_styles, "background")).or_else(|| element.attribute("bgcolor").map(str::to_owned));
            let mut column = 0u16;
            for cell in element.elements().filter(|cell| matches!(cell.name.as_str(), "td" | "th")) {
                while taken.contains(&(row, column)) {
                    column += 1;
                }
                if column >= 250 {
                    break;
                }
                let span = |name: &str, most: usize| cell.attribute(name).and_then(|span| span.trim().parse::<usize>().ok()).unwrap_or(1).clamp(1, most.max(1)) as u16;
                let (column_span, row_span) = (span("colspan", 250 - usize::from(column)), span("rowspan", rows.len() - usize::from(row)));
                for down in row..row + row_span {
                    for across in column..column + column_span {
                        taken.insert((down, across));
                    }
                }
                let styles = self.declarations(cell);
                let gap = padding.unwrap_or(75);
                let mut read = FlowCell {
                    row, column, row_span, column_span, margins: [gap.max(140), gap.max(140), gap, gap], header: *head || cell.name == "th",
                    borders: [if border.is_some() { Edge::solid(12, 0x80_8080) } else { Edge::default() }; 4],
                    fill: style(&styles, "background-color").or_else(|| style(&styles, "background")).or_else(|| cell.attribute("bgcolor").map(str::to_owned))
                        .or_else(|| row_fill.clone()).and_then(|value| value.to_ascii_lowercase().split_whitespace().find_map(color)),
                    vertical: match style(&styles, "vertical-align").or_else(|| cell.attribute("valign").map(str::to_owned)).map(|value| value.to_ascii_lowercase()).as_deref() {
                        Some("top") => CellAlign::Top, Some("bottom") => CellAlign::Bottom, _ => CellAlign::Center,
                    },
                    height: style(&styles, "height").or_else(|| cell.attribute("height").map(dimension)).filter(|value| !value.ends_with('%'))
                        .and_then(|value| length(&value, 1000, outer)).unwrap_or(0).clamp(0, 80_000),
                    ..FlowCell::default()
                };
                for (name, value) in &styles {
                    if name.starts_with("border") {
                        set_border(&mut read.borders, name, &value.to_ascii_lowercase(), 1000);
                    } else if name.starts_with("padding") {
                        let sides: Vec<i32> = value.split_whitespace().map(|value| length(value, 1000, outer).unwrap_or(0).max(0)).collect();
                        match (name.as_str(), sides.as_slice()) {
                            ("padding", [all]) => read.margins = [*all; 4],
                            ("padding", [down, across]) => read.margins = [*across, *across, *down, *down],
                            ("padding", [top, across, bottom]) => read.margins = [*across, *across, *top, *bottom],
                            ("padding", [top, right, bottom, left]) => read.margins = [*left, *right, *top, *bottom],
                            ("padding-left", [value]) => read.margins[0] = *value,
                            ("padding-right", [value]) => read.margins[1] = *value,
                            ("padding-top", [value]) => read.margins[2] = *value,
                            ("padding-bottom", [value]) => read.margins[3] = *value,
                            _ => {}
                        }
                    }
                }
                let given = style(&styles, "width").or_else(|| cell.attribute("width").map(dimension)).and_then(|value| length(&value, 1000, wanted.unwrap_or(outer)));
                if column_span == 1 {
                    let at = usize::from(column);
                    if widths.len() <= at {
                        widths.resize(at + 1, None);
                    }
                    if widths[at].is_none() {
                        widths[at] = given.filter(|width| *width > 0);
                    }
                }
                column += column_span;
                cells.push((cell, styles, read));
            }
        }
        table.rows = rows.len().min(5000) as u16;
        let columns = cells.iter().map(|(_, _, cell)| usize::from(cell.column + cell.column_span)).max().unwrap_or(0);
        widths.resize(columns, None);
        table.columns = share_widths(&widths, wanted, outer, &cells.iter().map(|(element, _, cell)| (
            usize::from(cell.column), usize::from(cell.column_span), plain(element).trim().chars().map(|letter| if letter.is_ascii() { 1 } else { 2 }).sum::<i32>(),
        )).collect::<Vec<_>>());
        table.repeat_header = rows.iter().any(|(_, head)| *head);
        for (element, styles, mut cell) in cells {
            self.width = (table.cell_width(&cell) - cell.margins[0] - cell.margins[1]).max(1000);
            let mut inner = look.clone();
            inner.paragraph = ParagraphLook { align: Align::Left, line: look.paragraph.line, ..ParagraphLook::default() };
            self.presentation(element, &mut inner);
            for (name, value) in &styles {
                if !name.starts_with("background") && !name.starts_with("padding") && !name.starts_with("border") && name != "width" && name != "height" {
                    self.apply(&mut inner, name, value, "td");
                }
            }
            let mut area = Gathered::default();
            self.children(element, &inner, &mut area, None);
            cell.blocks = finish(area, &inner);
            // A lone paragraph needs no room below it in its cell.
            if let Some(Block::Paragraph(last)) = cell.blocks.last_mut() {
                last.style.after = 0;
            }
            table.cells.push(cell);
        }
        self.width = outer;
        table
    }
}

/// The columns' widths from what the page gives, the room and how much text each holds.
pub fn share_widths(given: &[Option<i32>], wanted: Option<i32>, room: i32, texts: &[(usize, usize, i32)]) -> Vec<i32> {
    let count = given.len();
    if count == 0 {
        return Vec::new();
    }
    let known: i32 = given.iter().flatten().sum();
    let open = given.iter().filter(|width| width.is_none()).count();
    let mut widths: Vec<i32> = given.iter().map(|width| width.unwrap_or(0)).collect();
    if open > 0 {
        let mut needs = vec![2i32; count];
        for (column, span, text) in texts {
            for index in *column..(column + span).min(count) {
                needs[index] = needs[index].max((text / *span as i32).clamp(2, 60));
            }
        }
        let total: i32 = needs.iter().zip(given).filter(|(_, width)| width.is_none()).map(|(need, _)| need).sum();
        let natural = (total * 600 + 400 * open as i32).min((room - known).max(open as i32 * 1400));
        let left = wanted.map_or(natural, |wanted| (wanted - known).max(open as i32 * 700));
        for (index, width) in widths.iter_mut().enumerate() {
            if given[index].is_none() {
                *width = (i64::from(left) * i64::from(needs[index]) / i64::from(total.max(1))) as i32;
            }
        }
    }
    let sum: i32 = widths.iter().sum();
    let target = wanted.unwrap_or(sum).min(room);
    if sum > 0 && (sum > room || (open == 0 && (sum - target).abs() > sum / 50)) {
        for width in &mut widths {
            *width = (i64::from(*width) * i64::from(target) / i64::from(sum)) as i32;
        }
    }
    widths.iter().map(|width| (*width).max(300)).collect()
}

fn dimension(value: &str) -> String {
    let value = value.trim();
    if value.bytes().all(|byte| byte.is_ascii_digit() || byte == b'.') { format!("{value}px") } else { value.to_owned() }
}

/// A style sheet length in HWPUNIT; `size` is the letters' size and `whole` what a percentage is of.
pub fn length(value: &str, size: i32, whole: i32) -> Option<i32> {
    let value = value.trim().to_ascii_lowercase();
    let end = value.find(|letter: char| !(letter.is_ascii_digit() || matches!(letter, '.' | '-' | '+'))).unwrap_or(value.len());
    let number: f64 = value[..end].parse().ok()?;
    let unit = match value[end..].trim() {
        "" if number == 0.0 => 0.0,
        "px" => 75.0, "pt" => 100.0, "pc" => 1200.0, "in" => 7200.0, "cm" => MM * 10.0, "mm" => MM,
        "em" => f64::from(size), "rem" => 1200.0, "ex" | "ch" => f64::from(size) / 2.0, "%" => f64::from(whole) / 100.0,
        _ => return None,
    };
    let length = number * unit;
    length.is_finite().then(|| length.clamp(-1_000_000.0, 1_000_000.0).round() as i32)
}

fn family(value: &str) -> Option<String> {
    let name = value.split(',').next()?.trim().trim_matches(['"', '\'']).trim();
    let generic = matches!(name.to_ascii_lowercase().as_str(), "" | "inherit" | "initial" | "serif" | "sans-serif" | "monospace" | "cursive" | "system-ui" | "-apple-system");
    (!generic).then(|| name.to_owned())
}

fn set_border(borders: &mut [Edge; 4], name: &str, value: &str, size: i32) {
    let side = |name: &str| ["left", "right", "top", "bottom"].iter().position(|side| name.contains(side));
    let kind = |word: &str| Some(match word {
        "none" | "hidden" => EdgeKind::None, "solid" | "inset" | "outset" | "groove" | "ridge" => EdgeKind::Solid,
        "dashed" => EdgeKind::Dash, "dotted" => EdgeKind::Dot, "double" => EdgeKind::Double, _ => return None,
    });
    let width = |word: &str| match word {
        "thin" => Some(26), "medium" => Some(80), "thick" => Some(130),
        word => length(word, size, 0).map(|width| (f64::from(width) / MM * 100.0).round() as i32),
    };
    let words: Vec<&str> = value.split_whitespace().collect();
    let range = match side(name) { Some(index) => index..index + 1, None => 0..4 };
    if name.ends_with("-width") || name.ends_with("-style") || name.ends_with("-color") {
        for index in range {
            // top, right, bottom, left in a list of four
            let place = [3, 1, 0, 2][index];
            let word = words.get(match words.len() { 0 | 1 => 0, 2 => place % 2, 3 if place == 3 => 1, _ => place }).copied().unwrap_or_default();
            if name.ends_with("-width") {
                borders[index].width = width(word).unwrap_or(borders[index].width);
                if borders[index].width == 0 { borders[index].kind = EdgeKind::None; }
            } else if name.ends_with("-style") {
                borders[index].kind = kind(word).unwrap_or(borders[index].kind);
            } else {
                borders[index].color = color(word).unwrap_or(borders[index].color);
            }
        }
        return;
    }
    if name.contains("radius") || name.contains("collapse") || name.contains("spacing") || name.contains("image") {
        return;
    }
    let shown = words.iter().find_map(|word| kind(word));
    let thickness = words.iter().find_map(|word| width(word));
    let edge = match (shown, thickness) {
        (Some(EdgeKind::None), _) | (_, Some(0)) | (None, None) => Edge::default(),
        (shown, thickness) => Edge {
            kind: shown.unwrap_or(EdgeKind::Solid), width: thickness.unwrap_or(40).max(10), color: words.iter().find_map(|word| color(word)).unwrap_or(0),
        },
    };
    for index in range {
        borders[index] = edge;
    }
}

/// A style sheet colour: "#rgb", "rgb(…)" or a name.
pub fn color(text: &str) -> Option<u32> {
    let text = text.trim().trim_end_matches([';', ',']).to_ascii_lowercase();
    if text.starts_with('#') {
        return parse_hex_color(&text);
    }
    if let Some(inside) = text.strip_prefix("rgba(").or_else(|| text.strip_prefix("rgb(")) {
        let parts: Vec<f64> = inside.trim_end_matches(')').split([',', '/', ' ']).filter(|part| !part.is_empty()).filter_map(|part| {
            part.strip_suffix('%').map_or_else(|| part.parse().ok(), |part| part.parse::<f64>().ok().map(|value| value * 2.55))
        }).collect();
        if parts.len() < 3 || parts.get(3) == Some(&0.0) {
            return None;
        }
        let byte = |value: f64| value.clamp(0.0, 255.0) as u32;
        return Some(byte(parts[0]) << 16 | byte(parts[1]) << 8 | byte(parts[2]));
    }
    Some(match text.as_str() {
        "black" | "windowtext" => 0, "white" | "window" => 0xFF_FFFF, "red" => 0xFF_0000, "lime" => 0x00_FF00, "blue" => 0x00_00FF, "yellow" => 0xFF_FF00,
        "cyan" | "aqua" => 0x00_FFFF, "magenta" | "fuchsia" => 0xFF_00FF, "gray" | "grey" => 0x80_8080, "silver" => 0xC0_C0C0, "maroon" => 0x80_0000,
        "olive" => 0x80_8000, "green" => 0x00_8000, "purple" => 0x80_0080, "teal" => 0x00_8080, "navy" => 0x00_0080, "orange" => 0xFF_A500,
        "pink" => 0xFF_C0CB, "brown" => 0xA5_2A2A, "gold" => 0xFF_D700, "lightgray" | "lightgrey" => 0xD3_D3D3, "darkgray" | "darkgrey" => 0xA9_A9A9,
        "dimgray" => 0x69_6969, "darkblue" => 0x00_008B, "darkred" => 0x8B_0000, "darkgreen" => 0x00_6400, "lightblue" => 0xAD_D8E6,
        "lightyellow" => 0xFF_FFE0, "lightgreen" => 0x90_EE90, "skyblue" => 0x87_CEEB, "royalblue" => 0x41_69E1, "steelblue" => 0x46_82B4,
        "indigo" => 0x4B_0082, "violet" => 0xEE_82EE, "tomato" => 0xFF_6347, "crimson" => 0xDC_143C, "whitesmoke" => 0xF5_F5F5, "beige" => 0xF5_F5DC,
        _ => return None,
    })
}
