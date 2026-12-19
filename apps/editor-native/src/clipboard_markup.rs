//! Any program's clipboard HTML read into one plain form the document engine takes: paragraphs of
//! styled text, tables and embedded pictures. Hangul, Word, Excel and browsers each write HTML of
//! their own (style sheets, Office tags, unclosed elements, file pictures), so nothing here is
//! refused; what is not understood is passed over and its text kept.

use std::fmt::Write;

const MAX_DEPTH: usize = 120;
const MAX_CELLS: usize = 20_000;
const MAX_PICTURE: u64 = 32 * 1024 * 1024;

/// The content of a `HTML Format` clipboard block as `<p>`, `<span>`, `<br>`, `<img>` and
/// `<table>` elements with inline styles; None when there is nothing to paste in it.
pub(super) fn canonical(bytes: &[u8]) -> Option<String> {
    let end = bytes.iter().position(|byte| *byte == 0).unwrap_or(bytes.len());
    let bytes = &bytes[..end];
    let header = &bytes[..bytes.len().min(4096)];
    let offset = |key: &str| {
        header.split(|byte| *byte == b'\n').find_map(|line| {
            let line = std::str::from_utf8(line).ok()?.trim();
            let (name, value) = line.split_once(':')?;
            name.eq_ignore_ascii_case(key).then(|| value.trim().parse::<usize>().ok())?
        })
    };
    let first_tag = bytes.iter().position(|byte| *byte == b'<')?;
    let start = offset("StartHTML").filter(|start| *start < bytes.len()).unwrap_or(first_tag);
    let body = &bytes[start..];
    let marker = |name: &[u8]| body.windows(name.len()).position(|part| part.eq_ignore_ascii_case(name));
    // The comments stand where the copied part starts and ends even when the offsets are wrong.
    let from = marker(b"<!--StartFragment").or_else(|| marker(b"<!-- StartFragment"))
        .or_else(|| offset("StartFragment").and_then(|at| at.checked_sub(start)).filter(|at| *at <= body.len())).unwrap_or(0);
    let to = marker(b"<!--EndFragment").or_else(|| marker(b"<!-- EndFragment"))
        .or_else(|| offset("EndFragment").and_then(|at| at.checked_sub(start)).filter(|at| *at >= from && *at <= body.len()))
        .unwrap_or(body.len());
    // Marked positions count bytes; text that is not UTF-8 is read as the system's code page.
    let (html, from, to) = match std::str::from_utf8(body) {
        Ok(html) => (html.to_owned(), from, to),
        Err(_) => {
            let part = |bytes: &[u8]| super::rtf::system_text(bytes, 0);
            let (head, middle, tail) = (part(&body[..from]), part(&body[from..to.max(from)]), part(&body[to.max(from)..]));
            let (from, to) = (head.len(), head.len() + middle.len());
            (head + &middle + &tail, from, to)
        }
    };
    let dom = Dom::read(&html, from, to);
    let mut writer = Writer { dom: &dom, out: String::new(), line: None, cells: 0, lists: 0, word_lists: Vec::new() };
    let state = State::default();
    for &child in &dom.nodes[0].children {
        writer.node(child, &state, 0);
    }
    writer.end_paragraph();
    (writer.cells <= MAX_CELLS && (writer.out.contains("<p") || writer.out.contains("<table"))).then_some(writer.out)
}

/// Plain text as paragraphs; what is typed around them decides their shapes.
pub(super) fn from_text(text: &str) -> String {
    let mut out = String::with_capacity(text.len() + 64);
    for line in text.replace("\r\n", "\n").replace('\r', "\n").split('\n') {
        out.push_str("<p>");
        escape(&mut out, &line.chars().filter(|c| !c.is_control() || *c == '\t').collect::<String>());
        out.push_str("</p>");
    }
    out
}

/// One picture as a paragraph of its own, `width`×`height` in pixels.
pub(super) fn from_picture(picture: &[u8], width: u32, height: u32) -> String {
    format!("<p><img src=\"data:image/png;base64,{}\" width=\"{width}\" height=\"{height}\"></p>", base64(picture))
}

pub(super) fn escape(out: &mut String, text: &str) {
    for character in text.chars() {
        match character {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '\t' => out.push_str("&#9;"),
            '\u{a0}' => out.push(' '),
            _ => out.push(character),
        }
    }
}

pub(super) fn base64(bytes: &[u8]) -> String {
    const LETTERS: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for part in bytes.chunks(3) {
        let group = u32::from(part[0]) << 16 | u32::from(*part.get(1).unwrap_or(&0)) << 8 | u32::from(*part.get(2).unwrap_or(&0));
        for index in 0..4 {
            out.push(if index <= part.len() { char::from(LETTERS[(group >> (18 - 6 * index) & 63) as usize]) } else { '=' });
        }
    }
    out
}

// ───────────── Reading ─────────────

#[derive(Default)]
struct Element {
    tag: String,
    attributes: Vec<(String, String)>,
    /// Text of a text node.
    text: Option<String>,
    children: Vec<usize>,
    parent: usize,
    /// Whether the node stands in the copied part.
    copied: bool,
}

struct Rule {
    tag: String,
    class: String,
    style: String,
}

struct Dom {
    nodes: Vec<Element>,
    rules: Vec<Rule>,
}

const VOID: [&str; 12] = ["br", "img", "hr", "col", "meta", "link", "input", "base", "area", "wbr", "param", "source"];
const BLOCKS: [&str; 30] = [
    "p", "div", "table", "ul", "ol", "li", "h1", "h2", "h3", "h4", "h5", "h6", "pre", "blockquote", "center", "section", "article",
    "header", "footer", "main", "aside", "nav", "figure", "figcaption", "address", "dl", "dt", "dd", "hr", "form",
];

fn is_block(tag: &str) -> bool {
    BLOCKS.contains(&tag)
}

impl Dom {
    fn read(html: &str, from: usize, to: usize) -> Self {
        let mut dom = Self { nodes: vec![Element { tag: "#root".into(), ..Element::default() }], rules: Vec::new() };
        let mut current = 0;
        let mut at = 0;
        while at < html.len() {
            let rest = &html[at..];
            if !rest.starts_with('<') {
                let end = rest.find('<').unwrap_or(rest.len());
                // A text run may start before the copied part or end after it.
                let (first, last) = (at.max(from), (at + end).min(to));
                if first < last && html.is_char_boundary(first) && html.is_char_boundary(last) {
                    dom.add(current, Element { text: Some(entities(&html[first..last])), copied: true, ..Element::default() });
                }
                at += end;
                continue;
            }
            if let Some(comment) = rest.strip_prefix("<!--") {
                // Word hides list markers and pictures for old programs in conditional comments.
                at += 4 + comment.find("-->").map_or(comment.len(), |end| end + 3);
                continue;
            }
            if rest.starts_with("<!") || rest.starts_with("<?") {
                at += rest.find('>').map_or(rest.len(), |end| end + 1);
                continue;
            }
            let closing = rest.starts_with("</");
            let name_at = if closing { 2 } else { 1 };
            let name: String = rest[name_at..].chars().take_while(|c| c.is_ascii_alphanumeric() || matches!(c, ':' | '-' | '_'))
                .collect::<String>().to_ascii_lowercase();
            if name.is_empty() || !name.starts_with(|c: char| c.is_ascii_alphabetic()) {
                if at >= from && at < to {
                    dom.add(current, Element { text: Some("<".into()), copied: true, ..Element::default() });
                }
                at += 1;
                continue;
            }
            let (attributes, length, self_closed) = attributes(&rest[name_at + name.len()..]);
            let copied = at >= from && at < to;
            at += name_at + name.len() + length;
            if closing {
                current = dom.close(current, &name);
                continue;
            }
            if matches!(name.as_str(), "script" | "style" | "title" | "xml" | "noscript" | "template" | "svg" | "textarea") {
                if self_closed {
                    continue;
                }
                let close = format!("</{name}");
                let body = &html[at..];
                let end = find_ignoring_case(body, &close).unwrap_or(body.len());
                if name == "style" {
                    dom.rules.extend(rules(&body[..end]));
                }
                at += end;
                at += html[at..].find('>').map_or(html.len() - at, |close| close + 1);
                continue;
            }
            current = dom.imply_closes(current, &name);
            let node = dom.add(current, Element { tag: name.clone(), attributes, copied, ..Element::default() });
            if !self_closed && !VOID.contains(&name.as_str()) {
                current = node;
            }
        }
        dom
    }

    fn add(&mut self, parent: usize, mut element: Element) -> usize {
        element.parent = parent;
        self.nodes.push(element);
        let index = self.nodes.len() - 1;
        self.nodes[parent].children.push(index);
        index
    }

    /// The element left open after `</name>`; a closing tag nothing opened is passed over.
    fn close(&self, current: usize, name: &str) -> usize {
        let mut node = current;
        while node != 0 {
            if self.nodes[node].tag == name {
                return self.nodes[node].parent;
            }
            // A stray tag in a cell does not close the cell or its table.
            if matches!(self.nodes[node].tag.as_str(), "td" | "th" | "table") && !matches!(name, "td" | "th" | "tr" | "table" | "tbody" | "thead" | "tfoot" | "body" | "html") {
                return current;
            }
            node = self.nodes[node].parent;
        }
        current
    }

    /// Closes what `name` cannot stand in: a paragraph before a block, a cell before the next cell.
    fn imply_closes(&self, current: usize, name: &str) -> usize {
        let closes: &[&str] = match name {
            "li" => &["li"],
            "td" | "th" => &["td", "th"],
            "tr" => &["tr", "td", "th"],
            "tbody" | "thead" | "tfoot" => &["tbody", "thead", "tfoot", "tr", "td", "th"],
            "dt" | "dd" => &["dt", "dd"],
            _ if is_block(name) => &["p"],
            _ => return current,
        };
        let stops: &[&str] = match name {
            "li" => &["ul", "ol", "table", "td", "th"],
            "td" | "th" | "tr" | "tbody" | "thead" | "tfoot" => &["table"],
            _ => &["td", "th", "table", "li", "div", "body"],
        };
        let mut node = current;
        let mut left = current;
        while node != 0 && !stops.contains(&self.nodes[node].tag.as_str()) {
            if closes.contains(&self.nodes[node].tag.as_str()) {
                left = self.nodes[node].parent;
            }
            node = self.nodes[node].parent;
        }
        left
    }

    fn attribute(&self, node: usize, name: &str) -> Option<&str> {
        self.nodes[node].attributes.iter().find(|(key, _)| key == name).map(|(_, value)| value.as_str())
    }

    /// The declarations that apply to `node`, weakest first, names lower-cased.
    fn style(&self, node: usize) -> Vec<(String, String)> {
        let element = &self.nodes[node];
        let classes: Vec<&str> = self.attribute(node, "class").map(|list| list.split_whitespace().collect()).unwrap_or_default();
        let mut found = Vec::new();
        for pass in 0..2 {
            for rule in &self.rules {
                let tag = rule.tag.is_empty() || rule.tag == element.tag;
                let class = rule.class.is_empty() || classes.iter().any(|name| name.eq_ignore_ascii_case(&rule.class));
                if tag && class && (pass == 1) != rule.class.is_empty() {
                    declarations(&rule.style, &mut found);
                }
            }
        }
        if let Some(inline) = self.attribute(node, "style") {
            declarations(inline, &mut found);
        }
        found
    }

    /// Whether `node` or anything in it was copied.
    fn has_copied(&self, node: usize) -> bool {
        let mut stack = vec![node];
        while let Some(node) = stack.pop() {
            if self.nodes[node].copied {
                return true;
            }
            stack.extend(&self.nodes[node].children);
        }
        false
    }
}

fn find_ignoring_case(text: &str, part: &str) -> Option<usize> {
    text.as_bytes().windows(part.len()).position(|window| window.eq_ignore_ascii_case(part.as_bytes()))
}

/// The attributes after a tag's name, how many bytes they and the `>` take, and whether the tag
/// closes itself.
fn attributes(text: &str) -> (Vec<(String, String)>, usize, bool) {
    let bytes = text.as_bytes();
    let mut found = Vec::new();
    let mut at = 0;
    let mut closed = false;
    while at < bytes.len() {
        match bytes[at] {
            b'>' => return (found, at + 1, closed),
            b'/' => {
                closed = true;
                at += 1;
                continue;
            }
            byte if byte.is_ascii_whitespace() => {
                at += 1;
                continue;
            }
            _ => closed = false,
        }
        let start = at;
        while at < bytes.len() && !bytes[at].is_ascii_whitespace() && !matches!(bytes[at], b'=' | b'>') {
            at += 1;
        }
        let name = text[start..at].to_ascii_lowercase();
        let mut value_at = at;
        while value_at < bytes.len() && bytes[value_at].is_ascii_whitespace() {
            value_at += 1;
        }
        let mut value = String::new();
        if bytes.get(value_at) == Some(&b'=') {
            at = value_at + 1;
            while at < bytes.len() && bytes[at].is_ascii_whitespace() {
                at += 1;
            }
            let quote = bytes.get(at).copied().filter(|byte| matches!(byte, b'"' | b'\''));
            let start = at + usize::from(quote.is_some());
            at = start;
            while at < bytes.len() && match quote {
                Some(quote) => bytes[at] != quote,
                None => !bytes[at].is_ascii_whitespace() && bytes[at] != b'>',
            } {
                at += 1;
            }
            value = entities(&text[start..at]);
            if quote.is_some() && at < bytes.len() {
                at += 1;
            }
        } else if at == start {
            // A stray `=`.
            at += 1;
        }
        found.push((name, value));
    }
    (found, bytes.len(), closed)
}

fn entities(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find('&') {
        out.push_str(&rest[..at]);
        rest = &rest[at..];
        let name: String = rest[1..].chars().take_while(|c| c.is_ascii_alphanumeric() || *c == '#').take(12).collect();
        match entity(&name) {
            Some(character) => {
                out.push(character);
                rest = &rest[1 + name.len()..];
                rest = rest.strip_prefix(';').unwrap_or(rest);
            }
            None => {
                out.push('&');
                rest = &rest[1..];
            }
        }
    }
    out.push_str(rest);
    out
}

fn entity(name: &str) -> Option<char> {
    if let Some(number) = name.strip_prefix('#') {
        let value = match number.strip_prefix(['x', 'X']) {
            Some(hex) => u32::from_str_radix(hex, 16).ok()?,
            None => number.parse().ok()?,
        };
        return char::from_u32(value).filter(|character| *character != '\0');
    }
    const NAMES: [(&str, u32); 62] = [
        ("amp", 38), ("lt", 60), ("gt", 62), ("quot", 34), ("apos", 39), ("nbsp", 160), ("iexcl", 161), ("cent", 162), ("pound", 163),
        ("curren", 164), ("yen", 165), ("brvbar", 166), ("sect", 167), ("uml", 168), ("copy", 169), ("ordf", 170), ("laquo", 171),
        ("not", 172), ("shy", 173), ("reg", 174), ("macr", 175), ("deg", 176), ("plusmn", 177), ("sup2", 178), ("sup3", 179),
        ("acute", 180), ("micro", 181), ("para", 182), ("middot", 183), ("cedil", 184), ("sup1", 185), ("ordm", 186), ("raquo", 187),
        ("frac14", 188), ("frac12", 189), ("frac34", 190), ("iquest", 191), ("times", 215), ("divide", 247), ("ndash", 0x2013),
        ("mdash", 0x2014), ("lsquo", 0x2018), ("rsquo", 0x2019), ("sbquo", 0x201A), ("ldquo", 0x201C), ("rdquo", 0x201D),
        ("bull", 0x2022), ("hellip", 0x2026), ("permil", 0x2030), ("prime", 0x2032), ("lsaquo", 0x2039), ("rsaquo", 0x203A),
        ("euro", 0x20AC), ("trade", 0x2122), ("larr", 0x2190), ("uarr", 0x2191), ("rarr", 0x2192), ("darr", 0x2193),
        ("ensp", 0x2002), ("emsp", 0x2003), ("thinsp", 0x2009), ("infin", 0x221E),
    ];
    NAMES.iter().find(|(known, _)| *known == name).and_then(|(_, value)| char::from_u32(*value))
}

/// The simple rules (`p`, `.class`, `p.class`) of a style sheet.
fn rules(sheet: &str) -> Vec<Rule> {
    let mut text = String::with_capacity(sheet.len());
    let mut rest = sheet;
    while let Some(at) = rest.find("/*") {
        text.push_str(&rest[..at]);
        rest = rest[at..].find("*/").map_or("", |end| &rest[at + end + 2..]);
    }
    text.push_str(rest);
    let text = text.replace("<!--", " ").replace("-->", " ");
    let mut found = Vec::new();
    for block in text.split('}') {
        let Some((selectors, style)) = block.split_once('{') else { continue };
        if selectors.contains('@') || style.contains('{') {
            continue;
        }
        for selector in selectors.split(',') {
            let selector = selector.trim();
            if selector.is_empty() || selector.contains(|c: char| c.is_whitespace() || matches!(c, '>' | '+' | '~' | ':' | '#' | '[' | '*')) {
                continue;
            }
            let (tag, class) = selector.split_once('.').unwrap_or((selector, ""));
            if class.contains('.') || found.len() >= 4096 {
                continue;
            }
            found.push(Rule { tag: tag.to_ascii_lowercase(), class: class.to_owned(), style: style.to_owned() });
        }
    }
    found
}

fn declarations(style: &str, found: &mut Vec<(String, String)>) {
    for part in style.split(';') {
        if let Some((name, value)) = part.split_once(':') {
            let value = value.trim().trim_end_matches("!important").trim();
            found.push((name.trim().to_ascii_lowercase(), value.to_owned()));
        }
    }
}

// ───────────── Writing ─────────────

#[derive(Clone, Default)]
struct State {
    family: Option<String>,
    far_east: Option<String>,
    size: Option<f64>,
    bold: bool,
    italic: bool,
    underline: bool,
    strike: bool,
    color: Option<String>,
    background: Option<String>,
    /// 1 above the line, -1 below it.
    script: i8,
    spacing: Option<f64>,
    preserve: bool,
    align: Option<String>,
    left: f64,
    right: f64,
    indent: f64,
    top: f64,
    bottom: f64,
    line_height: Option<String>,
    /// How deep in lists, and what the innermost one is.
    depth: usize,
    list: Option<List>,
    /// The list mark the next paragraph takes.
    item: Option<String>,
}

#[derive(Clone)]
struct List {
    ordered: bool,
    id: usize,
    format: u8,
    start: usize,
}

struct Line {
    open: String,
    body: String,
    /// The last letter written was a space that stands for any amount of white space.
    spaced: bool,
    breaks: usize,
}

struct Writer<'a> {
    dom: &'a Dom,
    out: String,
    line: Option<Line>,
    cells: usize,
    lists: usize,
    word_lists: Vec<String>,
}

impl Writer<'_> {
    fn node(&mut self, node: usize, state: &State, depth: usize) {
        let element = &self.dom.nodes[node];
        if let Some(text) = &element.text {
            return self.text(text, state);
        }
        if depth > MAX_DEPTH {
            return;
        }
        let tag = element.tag.as_str();
        match tag {
            "head" | "object" | "iframe" | "select" | "button" | "video" | "audio" | "canvas" => return,
            "br" => {
                if element.copied {
                    let line = self.begin(state);
                    line.breaks += 1;
                    line.spaced = true;
                }
                return;
            }
            "img" | "v:imagedata" => {
                if element.copied {
                    self.picture(node, state);
                }
                return;
            }
            "hr" => return self.end_paragraph(),
            // Office's own tags hold settings, except for these.
            _ if tag.contains(':') && !matches!(tag, "o:p" | "v:shape") && !tag.starts_with("st1:") => return,
            _ => {}
        }
        let style = self.dom.style(node);
        let value = |name: &str| style.iter().rev().find(|(key, _)| key == name).map(|(_, value)| value.as_str());
        if value("display").is_some_and(|value| value.eq_ignore_ascii_case("none"))
            || value("mso-hide").is_some_and(|value| value.eq_ignore_ascii_case("all"))
            || value("mso-list").is_some_and(|value| value.eq_ignore_ascii_case("ignore"))
        {
            return;
        }
        let block = is_block(tag) || matches!(tag, "body" | "html" | "caption")
            || value("display").is_some_and(|value| value.eq_ignore_ascii_case("block"));
        let mut inner = state.clone();
        self.apply(node, &style, block, &mut inner);
        if tag == "table" {
            self.end_paragraph();
            self.table(node, &style, &inner, depth);
            return;
        }
        if matches!(tag, "ul" | "ol") {
            self.lists += usize::from(tag == "ol");
            let kind = value("list-style-type").or_else(|| value("list-style")).or_else(|| self.dom.attribute(node, "type")).unwrap_or("");
            inner.list = Some(List {
                ordered: tag == "ol",
                id: self.lists.saturating_sub(1),
                format: match kind {
                    "I" | "upper-roman" => 2,
                    "i" | "lower-roman" => 3,
                    "A" | "upper-alpha" | "upper-latin" => 4,
                    "a" | "lower-alpha" | "lower-latin" => 5,
                    _ => 0,
                },
                start: self.dom.attribute(node, "start").and_then(|start| start.trim().parse().ok()).unwrap_or(1),
            });
            inner.depth += 1;
        }
        if block {
            self.end_paragraph();
        }
        if tag == "li" {
            let level = inner.depth.saturating_sub(1).min(6);
            inner.item = match &inner.list {
                Some(list) if list.ordered => Some(format!("number:{}:{level}:.:{}:{}", list.id, list.start, list.format)),
                _ => Some(format!("bullet:{level}:{}", ['●', '○', '■'][level % 3])),
            };
        } else if let Some(list) = value("mso-list") {
            inner.item = self.word_list(node, list);
        }
        let before = self.out.len();
        for &child in &element.children {
            self.node(child, &inner, depth + 1);
            // Only the first paragraph of an item carries its mark.
            if inner.item.is_some() && (self.line.is_some() || self.out.len() > before) {
                inner.item = None;
            }
        }
        if block {
            // An empty line people typed (`<p><br></p>`) stays an empty line.
            self.end_paragraph();
        }
    }

    /// Word writes a list item as a paragraph with the mark as hidden text.
    fn word_list(&mut self, node: usize, list: &str) -> Option<String> {
        let level = list.split_whitespace().find_map(|part| part.strip_prefix("level")?.parse::<usize>().ok())?.clamp(1, 7) - 1;
        let key = list.split_whitespace().filter(|part| !part.starts_with("level")).collect::<Vec<_>>().join(" ");
        let mut mark = String::new();
        let mut stack = vec![(node, false)];
        while let Some((node, inside)) = stack.pop() {
            let element = &self.dom.nodes[node];
            if let Some(text) = element.text.as_ref().filter(|_| inside) {
                mark.push_str(text);
            }
            let marks = inside || self.dom.attribute(node, "style").is_some_and(|style| {
                style.to_ascii_lowercase().replace(' ', "").contains("mso-list:ignore")
            });
            stack.extend(element.children.iter().rev().map(|child| (*child, marks)));
        }
        let mark = mark.trim().to_owned();
        let letters: String = mark.chars().filter(|c| c.is_alphanumeric()).collect();
        if letters.is_empty() || letters == "o" || letters == "l" || letters == "n" || letters == "u" {
            return Some(format!("bullet:{level}:{}", ['●', '○', '■'][level % 3]));
        }
        let id = self.word_lists.iter().position(|known| *known == key).unwrap_or_else(|| {
            self.word_lists.push(key);
            self.word_lists.len() - 1
        });
        let format = match letters.chars().next() {
            Some(first) if first.is_ascii_digit() => 0,
            Some('i') => 3,
            Some('I') => 2,
            Some(first) if first.is_ascii_lowercase() => 5,
            Some(first) if first.is_ascii_uppercase() => 4,
            Some('가'..='하') => 8,
            _ => 0,
        };
        let tail = mark.chars().last().filter(|c| matches!(c, '.' | ')')).unwrap_or('.');
        // Lists of Word count after the page's own ones.
        Some(format!("number:{}:{level}:{tail}:1:{format}", 100 + id.min(99)))
    }

    fn apply(&self, node: usize, style: &[(String, String)], block: bool, state: &mut State) {
        let tag = self.dom.nodes[node].tag.as_str();
        let attribute = |name: &str| self.dom.attribute(node, name);
        if block {
            (state.top, state.bottom, state.indent) = (0.0, 0.0, 0.0);
        }
        match tag {
            "b" | "strong" | "th" => state.bold = true,
            "i" | "em" | "cite" | "var" | "dfn" => state.italic = true,
            "u" | "ins" => state.underline = true,
            "s" | "strike" | "del" => state.strike = true,
            "sup" => state.script = 1,
            "sub" => state.script = -1,
            "mark" => state.background = Some("#ffff00".into()),
            "center" => state.align = Some("center".into()),
            "blockquote" | "dd" => state.left += 30.0,
            "pre" => state.preserve = true,
            "h1" | "h2" | "h3" | "h4" | "h5" | "h6" => {
                state.bold = true;
                state.size = Some([24.0, 18.0, 14.0, 12.0, 10.0, 8.0][usize::from(tag.as_bytes()[1] - b'1').min(5)]);
            }
            "ul" | "ol" => state.left += if state.depth == 0 { 0.0 } else { 15.0 },
            "font" => {
                if let Some(face) = attribute("face").and_then(family) {
                    state.family = Some(face);
                }
                if let Some(size) = attribute("size").and_then(|size| size.trim().parse::<usize>().ok()) {
                    state.size = Some([7.5, 10.0, 12.0, 13.5, 18.0, 24.0, 36.0][size.clamp(1, 7) - 1]);
                }
                if let Some(value) = attribute("color").and_then(color) {
                    state.color = Some(value);
                }
            }
            _ => {}
        }
        if block || matches!(tag, "td" | "th" | "tr") {
            if let Some(align) = attribute("align").and_then(alignment) {
                state.align = Some(align);
            }
        }
        for (name, value) in style {
            let lower = value.to_ascii_lowercase();
            let em = state.size.unwrap_or(10.0);
            match name.as_str() {
                "font-family" => state.family = family(value).or(state.family.take()),
                "mso-fareast-font-family" => state.far_east = family(value).or(state.far_east.take()),
                "font-size" => state.size = font_size(&lower, em).or(state.size),
                "font" => {
                    state.bold = lower.contains("bold") || state.bold;
                    state.italic = lower.contains("italic") || state.italic;
                }
                "font-weight" => state.bold = lower.starts_with("bold") || lower.parse::<u32>().is_ok_and(|weight| weight >= 600),
                "font-style" => state.italic = lower.starts_with("italic") || lower.starts_with("oblique"),
                "text-decoration" | "text-decoration-line" => {
                    if lower.contains("none") {
                        (state.underline, state.strike) = (false, false);
                    }
                    state.underline |= lower.contains("underline");
                    state.strike |= lower.contains("line-through");
                }
                "color" => state.color = color(&lower).or(state.color.take()),
                "background" | "background-color" | "mso-highlight" if !block && !matches!(tag, "td" | "th" | "tr" | "tbody" | "thead" | "tfoot") => {
                    if lower.contains("transparent") || lower == "none" {
                        state.background = None;
                    } else {
                        state.background = lower.split_whitespace().find_map(color).or_else(|| color(&lower)).or(state.background.take());
                    }
                }
                "vertical-align" if !matches!(tag, "td" | "th" | "tr") => match lower.as_str() {
                    "super" => state.script = 1,
                    "sub" => state.script = -1,
                    "baseline" => state.script = 0,
                    _ => {}
                },
                "letter-spacing" => state.spacing = length(&lower, em),
                "white-space" => state.preserve = lower.starts_with("pre") || lower.contains("break-spaces"),
                "mso-spacerun" => state.preserve |= lower == "yes",
                "text-align" => state.align = alignment(&lower).or(state.align.take()),
                "line-height" => state.line_height = line_height(&lower, em),
                "text-indent" if block => state.indent = length(&lower, em).unwrap_or(0.0),
                "margin-top" if block => state.top = length(&lower, em).unwrap_or(0.0).max(0.0),
                "margin-bottom" if block => state.bottom = length(&lower, em).unwrap_or(0.0).max(0.0),
                "margin-left" | "padding-left" if block && !matches!(tag, "ul" | "ol" | "table") => state.left += length(&lower, em).unwrap_or(0.0),
                "margin-right" if block && tag != "table" => state.right += length(&lower, em).unwrap_or(0.0),
                "margin" if block && tag != "table" => {
                    let parts: Vec<f64> = lower.split_whitespace().map(|part| length(part, em).unwrap_or(0.0)).collect();
                    let (top, right, bottom, left) = match parts[..] {
                        [all] => (all, all, all, all),
                        [y, x] => (y, x, y, x),
                        [top, x, bottom] => (top, x, bottom, x),
                        [top, right, bottom, left, ..] => (top, right, bottom, left),
                        [] => (0.0, 0.0, 0.0, 0.0),
                    };
                    (state.top, state.bottom) = (top.max(0.0), bottom.max(0.0));
                    state.left += left;
                    state.right += right;
                }
                _ => {}
            }
        }
    }

    /// The paragraph being written, started when there is none.
    fn begin(&mut self, state: &State) -> &mut Line {
        self.line.get_or_insert_with(|| {
            let mut css = String::new();
            if let Some(align) = &state.align {
                let _ = write!(css, "text-align:{align};");
            }
            let listed = state.item.is_some();
            for (name, value) in [
                ("margin-left", state.left.clamp(0.0, 2000.0)), ("margin-right", state.right.clamp(0.0, 2000.0)),
                ("text-indent", if listed { 0.0 } else { state.indent.clamp(-2000.0, 2000.0) }),
                ("margin-top", state.top.min(500.0)), ("margin-bottom", state.bottom.min(500.0)),
            ] {
                if value.abs() > 0.05 {
                    let _ = write!(css, "{name}:{value:.2}pt;");
                }
            }
            if let Some(height) = &state.line_height {
                let _ = write!(css, "line-height:{height};");
            }
            if let Some(item) = &state.item {
                let _ = write!(css, "-jueony-list:{item};");
            }
            let open = if css.is_empty() { "<p>".into() } else { format!("<p style=\"{css}\">") };
            Line { open, body: String::new(), spaced: true, breaks: 0 }
        })
    }

    fn end_paragraph(&mut self) {
        let Some(mut line) = self.line.take() else { return };
        if line.body.is_empty() && line.breaks == 0 {
            return;
        }
        if line.body.ends_with(" </span>") && line.spaced {
            line.body.truncate(line.body.len() - " </span>".len());
            line.body.push_str("</span>");
        } else if line.spaced && line.body.ends_with(' ') {
            line.body.pop();
        }
        // The break before a block's end shows no line of its own, unless it is all there is.
        self.out.push_str(&line.open);
        self.out.push_str(&line.body);
        self.out.push_str("</p>");
        for _ in 0..line.breaks.saturating_sub(1).min(100) {
            self.out.push_str("<p></p>");
        }
    }

    fn text(&mut self, text: &str, state: &State) {
        let mut piece = String::new();
        if state.preserve {
            let text = text.replace("\r\n", "\n").replace('\r', "\n");
            if text.is_empty() {
                return;
            }
            piece.push_str(&text);
        } else {
            let mut spaced = self.line.as_ref().is_none_or(|line| line.spaced);
            for character in text.chars() {
                if matches!(character, ' ' | '\t' | '\n' | '\r' | '\u{c}') {
                    if !spaced {
                        piece.push(' ');
                    }
                    spaced = true;
                } else {
                    piece.push(character);
                    spaced = false;
                }
            }
            if piece.is_empty() {
                return;
            }
        }
        let ends_spaced = !state.preserve && piece.ends_with(' ');
        let piece: String = piece.chars().filter(|c| !c.is_control() || matches!(c, '\t' | '\n')).filter(|c| !matches!(c, '\u{ad}' | '\u{200b}' | '\u{feff}')).collect();
        if piece.is_empty() {
            return;
        }
        let css = character_css(state);
        let line = self.begin(state);
        for _ in 0..std::mem::take(&mut line.breaks) {
            line.body.push_str("<br>");
        }
        let mut escaped = String::with_capacity(piece.len() + 16);
        escape(&mut escaped, &piece);
        let escaped = escaped.replace('\n', "<br>");
        if css.is_empty() {
            line.body.push_str(&escaped);
        } else {
            let _ = write!(line.body, "<span style=\"{css}\">{escaped}</span>");
        }
        line.spaced = ends_spaced;
    }

    fn picture(&mut self, node: usize, state: &State) {
        let Some(source) = self.dom.attribute(node, "src") else { return };
        let Some((data, kind)) = picture_data(source) else { return };
        let style = self.dom.style(node);
        let size = |name: &str| {
            let css = style.iter().rev().find(|(key, _)| key == name).and_then(|(_, value)| length(&value.to_ascii_lowercase(), 10.0));
            css.map(|points| points * 96.0 / 72.0)
                .or_else(|| self.dom.attribute(node, name)?.trim().trim_end_matches("px").parse().ok())
                .filter(|size: &f64| *size >= 1.0 && *size < 20_000.0)
        };
        let natural = jueony_editor_native::Jueony::inline_picture_pixels(&data).ok().map(|(width, height)| (f64::from(width), f64::from(height)));
        let (width, height) = match (size("width"), size("height"), natural) {
            (Some(width), Some(height), _) => (width, height),
            (Some(width), None, Some(natural)) => (width, width * natural.1 / natural.0),
            (None, Some(height), Some(natural)) => (height * natural.0 / natural.1, height),
            (_, _, Some(natural)) => natural,
            _ => return,
        };
        // A pixel that only counts visits is no picture.
        if width <= 2.0 && height <= 2.0 {
            return;
        }
        let image = format!("<img src=\"data:image/{kind};base64,{}\" width=\"{width:.0}\" height=\"{height:.0}\">", base64(&data));
        let line = self.begin(state);
        for _ in 0..std::mem::take(&mut line.breaks) {
            line.body.push_str("<br>");
        }
        line.body.push_str(&image);
        line.spaced = false;
    }

    // ───────────── Tables ─────────────

    fn table(&mut self, table: usize, style: &[(String, String)], state: &State, depth: usize) {
        let mut rows: Vec<(usize, bool)> = Vec::new();
        let mut columns: Vec<f64> = Vec::new();
        let mut captions = Vec::new();
        let mut stack: Vec<(usize, bool)> = self.dom.nodes[table].children.iter().rev().map(|child| (*child, false)).collect();
        while let Some((node, head)) = stack.pop() {
            match self.dom.nodes[node].tag.as_str() {
                "tr" => rows.push((node, head)),
                "caption" => captions.push(node),
                "col" => {
                    let width = self.measure(node, "width").unwrap_or(0.0);
                    let span = self.dom.attribute(node, "span").and_then(|span| span.trim().parse().ok()).unwrap_or(1usize).clamp(1, 256);
                    columns.extend(std::iter::repeat_n(width, span));
                }
                "tbody" | "tfoot" | "colgroup" | "form" => stack.extend(self.dom.nodes[node].children.iter().rev().map(|child| (*child, false))),
                "thead" => stack.extend(self.dom.nodes[node].children.iter().rev().map(|child| (*child, true))),
                _ => {}
            }
        }
        rows.retain(|(row, _)| self.dom.has_copied(*row));
        let mut base = state.clone();
        (base.left, base.right, base.indent, base.top, base.bottom) = (0.0, 0.0, 0.0, 0.0, 0.0);
        (base.item, base.list, base.depth, base.background) = (None, None, 0, None);
        for caption in captions {
            self.node(caption, &base, depth + 1);
        }
        self.end_paragraph();
        if rows.is_empty() {
            // Nothing but stray text in it.
            for &child in &self.dom.nodes[table].children {
                self.node(child, &base, depth + 1);
            }
            return;
        }
        let line = self.dom.attribute(table, "border").map(|border| border.trim().parse::<f64>().unwrap_or(1.0)).filter(|border| *border > 0.0);
        let default_border = line.map(|_| "0.75pt solid #000000".to_owned());
        let padding = self.dom.attribute(table, "cellpadding").and_then(|value| value.trim().parse::<f64>().ok()).map(|pixels| pixels * 0.75);
        let fill = background(style).or_else(|| self.dom.attribute(table, "bgcolor").and_then(color));
        self.out.push_str("<table>");
        // How many more rows a merged cell covers each column for.
        let mut covered: Vec<usize> = Vec::new();
        for (row, head) in rows {
            let row_style = self.dom.style(row);
            let mut row_state = base.clone();
            self.apply(row, &row_style, false, &mut row_state);
            let row_fill = background(&row_style).or_else(|| self.dom.attribute(row, "bgcolor").and_then(color)).or_else(|| fill.clone());
            let row_height = self.measure(row, "height");
            self.out.push_str("<tr>");
            let mut column = 0;
            for &cell in &self.dom.nodes[row].children {
                let tag = self.dom.nodes[cell].tag.as_str();
                if !matches!(tag, "td" | "th") {
                    continue;
                }
                self.cells += 1;
                if self.cells > MAX_CELLS {
                    break;
                }
                while covered.get(column).is_some_and(|rows| *rows > 0) {
                    column += 1;
                }
                let span = |name: &str, most: usize| {
                    self.dom.attribute(cell, name).and_then(|span| span.trim().parse::<usize>().ok()).unwrap_or(1).clamp(1, most)
                };
                let (across, down) = (span("colspan", 256), span("rowspan", 1000));
                if covered.len() < column + across {
                    covered.resize(column + across, 0);
                }
                for rows in &mut covered[column..column + across] {
                    *rows = down;
                }
                let cell_style = self.dom.style(cell);
                let mut cell_state = row_state.clone();
                self.apply(cell, &cell_style, false, &mut cell_state);
                let width = self.measure(cell, "width").or_else(|| {
                    let sum: f64 = columns.iter().skip(column).take(across).sum();
                    (sum > 0.0).then_some(sum)
                });
                let mut css = String::new();
                if let Some(width) = width.filter(|width| *width > 1.0) {
                    let _ = write!(css, "width:{width:.2}pt;");
                }
                if let Some(height) = self.measure(cell, "height").or(row_height).filter(|height| *height > 1.0) {
                    let _ = write!(css, "height:{height:.2}pt;");
                }
                cell_css(&cell_style, default_border.as_deref(), padding, &mut css);
                let attribute = |name: &str| self.dom.attribute(cell, name).or_else(|| self.dom.attribute(row, name));
                if let Some(fill) = background(&cell_style).or_else(|| self.dom.attribute(cell, "bgcolor").and_then(color)).or_else(|| row_fill.clone()) {
                    let _ = write!(css, "background-color:{fill};");
                }
                let vertical = cell_style.iter().rev().find(|(name, _)| name == "vertical-align").map(|(_, value)| value.to_ascii_lowercase())
                    .or_else(|| attribute("valign").map(str::to_ascii_lowercase));
                let _ = write!(css, "vertical-align:{};", match vertical.as_deref() {
                    Some("top") => "top",
                    Some("bottom") => "bottom",
                    _ => "middle",
                });
                let name = if head { "th" } else { "td" };
                let _ = write!(self.out, "<{name} style=\"{css}\"");
                if across > 1 {
                    let _ = write!(self.out, " colspan=\"{across}\"");
                }
                if down > 1 {
                    let _ = write!(self.out, " rowspan=\"{down}\"");
                }
                self.out.push('>');
                for &child in &self.dom.nodes[cell].children {
                    self.node(child, &cell_state, depth + 2);
                }
                self.end_paragraph();
                let _ = write!(self.out, "</{name}>");
                column += across;
            }
            for rows in &mut covered {
                *rows = rows.saturating_sub(1);
            }
            self.out.push_str("</tr>");
        }
        self.out.push_str("</table>");
    }

    /// `width` or `height` of an element in points, from its style or its attribute.
    fn measure(&self, node: usize, name: &str) -> Option<f64> {
        let style = self.dom.style(node);
        style.iter().rev().find(|(key, _)| key == name).and_then(|(_, value)| length(&value.to_ascii_lowercase(), 10.0)).or_else(|| {
            let value = self.dom.attribute(node, name)?.trim();
            value.trim_end_matches("px").parse::<f64>().ok().map(|pixels| pixels * 0.75)
        })
    }
}

fn character_css(state: &State) -> String {
    let mut css = String::new();
    if let Some(family) = &state.family {
        let _ = write!(css, "font-family:{family};");
    }
    if let Some(family) = &state.far_east {
        let _ = write!(css, "mso-fareast-font-family:{family};");
    }
    if let Some(size) = state.size {
        let _ = write!(css, "font-size:{:.1}pt;", size.clamp(1.0, 400.0));
    }
    if state.bold {
        css.push_str("font-weight:bold;");
    }
    if state.italic {
        css.push_str("font-style:italic;");
    }
    if state.underline || state.strike {
        let _ = write!(css, "text-decoration:{}{};", if state.underline { "underline " } else { "" }, if state.strike { "line-through" } else { "" });
    }
    if let Some(color) = &state.color {
        let _ = write!(css, "color:{color};");
    }
    if let Some(color) = &state.background {
        let _ = write!(css, "background-color:{color};");
    }
    if state.script != 0 {
        css.push_str(if state.script > 0 { "vertical-align:super;" } else { "vertical-align:sub;" });
    }
    if let Some(spacing) = state.spacing.filter(|spacing| spacing.abs() > 0.01) {
        let _ = write!(css, "letter-spacing:{spacing:.2}pt;");
    }
    css
}

/// The first named font of a list; general families leave the document's own font.
fn family(list: &str) -> Option<String> {
    list.split(',').map(|name| name.trim().trim_matches(['\'', '"']).trim()).find(|name| {
        let general = ["serif", "sans-serif", "monospace", "cursive", "fantasy", "system-ui", "inherit", "initial", "unset", "blinkmacsystemfont"];
        !name.is_empty() && !name.starts_with('-') && !general.contains(&name.to_ascii_lowercase().as_str())
            && !name.contains(['"', '<', '>', ';', ':', '(', '&']) && name.chars().count() <= 64
    }).map(str::to_owned)
}

fn alignment(value: &str) -> Option<String> {
    Some(match value.trim().to_ascii_lowercase().as_str() {
        "left" | "start" | "-webkit-left" => "left",
        "right" | "end" | "-webkit-right" => "right",
        "center" | "middle" | "-webkit-center" => "center",
        "justify" | "distribute" => "justify",
        _ => return None,
    }.to_owned())
}

/// A CSS length in points.
fn length(value: &str, em: f64) -> Option<f64> {
    let value = value.trim();
    let digits = value.find(|c: char| !(c.is_ascii_digit() || matches!(c, '.' | '-' | '+'))).unwrap_or(value.len());
    let number: f64 = value[..digits].parse().ok()?;
    let points = match value[digits..].trim() {
        "pt" => number,
        "px" | "" => number * 0.75,
        "cm" => number * 72.0 / 2.54,
        "mm" => number * 72.0 / 25.4,
        "in" => number * 72.0,
        "pc" => number * 12.0,
        "em" => number * em,
        "rem" => number * 12.0,
        "ex" | "ch" => number * em / 2.0,
        _ => return None,
    };
    points.is_finite().then_some(points)
}

fn font_size(value: &str, current: f64) -> Option<f64> {
    if let Some(percent) = value.strip_suffix('%') {
        return percent.trim().parse::<f64>().ok().map(|percent| current * percent / 100.0);
    }
    Some(match value {
        "xx-small" => 6.75,
        "x-small" => 7.5,
        "small" => 9.75,
        "medium" => 12.0,
        "large" => 13.5,
        "x-large" => 18.0,
        "xx-large" => 24.0,
        "smaller" => current / 1.2,
        "larger" => current * 1.2,
        _ => return length(value, current).filter(|size| *size > 0.0),
    })
}

fn line_height(value: &str, em: f64) -> Option<String> {
    if let Some(percent) = value.strip_suffix('%') {
        return percent.trim().parse::<f64>().ok().filter(|percent| (50.0..=500.0).contains(percent)).map(|percent| format!("{percent:.0}%"));
    }
    if let Ok(times) = value.parse::<f64>() {
        return (0.5..=5.0).contains(&times).then(|| format!("{:.0}%", times * 100.0));
    }
    length(value, em).filter(|points| *points > 1.0).map(|points| format!("{:.1}px", points * 96.0 / 72.0))
}

/// A colour as `#rrggbb`; None for what stands for no or the usual colour.
pub(super) fn color(value: &str) -> Option<String> {
    let value = value.trim().to_ascii_lowercase();
    if let Some(hex) = value.strip_prefix('#') {
        let digits: String = hex.chars().take_while(char::is_ascii_hexdigit).collect();
        return match digits.len() {
            3 | 4 => Some(format!("#{}", digits.chars().take(3).flat_map(|digit| [digit, digit]).collect::<String>())),
            6 | 8 => Some(format!("#{}", &digits[..6])),
            _ => None,
        };
    }
    if let Some(parts) = value.strip_prefix("rgb").and_then(|rest| rest.split_once('(')).map(|(_, parts)| parts.trim_end_matches(')')) {
        let parts: Vec<f64> = parts.split([',', ' ', '/']).filter(|part| !part.trim().is_empty())
            .filter_map(|part| part.trim().trim_end_matches('%').parse().ok()).collect();
        let [red, green, blue, ..] = parts[..] else { return None };
        if parts.get(3).is_some_and(|alpha| *alpha == 0.0) {
            return None;
        }
        return Some(format!("#{:02x}{:02x}{:02x}", red.clamp(0.0, 255.0) as u8, green.clamp(0.0, 255.0) as u8, blue.clamp(0.0, 255.0) as u8));
    }
    if value.len() == 6 && value.chars().all(|c| c.is_ascii_hexdigit()) {
        return Some(format!("#{value}"));
    }
    const NAMES: [(&str, &str); 44] = [
        ("black", "000000"), ("windowtext", "000000"), ("white", "ffffff"), ("window", "ffffff"), ("red", "ff0000"), ("green", "008000"),
        ("blue", "0000ff"), ("yellow", "ffff00"), ("gray", "808080"), ("grey", "808080"), ("silver", "c0c0c0"), ("maroon", "800000"),
        ("navy", "000080"), ("teal", "008080"), ("olive", "808000"), ("purple", "800080"), ("lime", "00ff00"), ("aqua", "00ffff"),
        ("cyan", "00ffff"), ("fuchsia", "ff00ff"), ("magenta", "ff00ff"), ("orange", "ffa500"), ("pink", "ffc0cb"), ("brown", "a52a2a"),
        ("darkred", "8b0000"), ("darkblue", "00008b"), ("darkgreen", "006400"), ("darkgray", "a9a9a9"), ("darkgrey", "a9a9a9"),
        ("lightgray", "d3d3d3"), ("lightgrey", "d3d3d3"), ("lightblue", "add8e6"), ("lightgreen", "90ee90"), ("lightyellow", "ffffe0"),
        ("gold", "ffd700"), ("violet", "ee82ee"), ("indigo", "4b0082"), ("crimson", "dc143c"), ("tomato", "ff6347"), ("skyblue", "87ceeb"),
        ("beige", "f5f5dc"), ("khaki", "f0e68c"), ("whitesmoke", "f5f5f5"), ("dimgray", "696969"),
    ];
    NAMES.iter().find(|(name, _)| *name == value).map(|(_, hex)| format!("#{hex}"))
}

fn background(style: &[(String, String)]) -> Option<String> {
    style.iter().rev().filter(|(name, _)| matches!(name.as_str(), "background-color" | "background"))
        .find_map(|(_, value)| color(value).or_else(|| value.split_whitespace().find_map(color)))
}

/// Borders and padding of a cell, each side on its own.
fn cell_css(style: &[(String, String)], default_border: Option<&str>, padding: Option<f64>, css: &mut String) {
    const SIDES: [&str; 4] = ["top", "right", "bottom", "left"];
    let (default_width, default_kind) = if default_border.is_some() { (0.75, "solid") } else { (0.0, "none") };
    // Width, kind and colour of each side.
    let mut borders: [(f64, String, String); 4] = std::array::from_fn(|_| (default_width, default_kind.to_owned(), "#000000".to_owned()));
    let mut paddings: [Option<f64>; 4] = [padding; 4];
    for (name, value) in style {
        let lower = value.to_ascii_lowercase();
        if let Some(rest) = name.strip_prefix("padding") {
            let parts: Vec<f64> = lower.split_whitespace().map(|part| length(part, 10.0).unwrap_or(0.0).max(0.0)).collect();
            match SIDES.iter().position(|side| rest == format!("-{side}")) {
                Some(side) => paddings[side] = parts.first().copied(),
                None if rest.is_empty() => {
                    for (side, padding) in paddings.iter_mut().enumerate() {
                        *padding = four(&parts, side).copied();
                    }
                }
                None => {}
            }
            continue;
        }
        let Some(rest) = name.strip_prefix("border") else { continue };
        let mut sides = 0..4;
        let mut part = rest;
        if let Some(side) = SIDES.iter().position(|side| rest.strip_prefix('-').is_some_and(|rest| rest.starts_with(side))) {
            sides = side..side + 1;
            part = &rest[1 + SIDES[side].len()..];
        }
        let words = words(&lower);
        match part {
            "" => {
                let mut line = (if lower.contains("none") || lower.contains("hidden") || lower == "0" { 0.0 } else { 2.25 }, "none".to_owned(), "#000000".to_owned());
                for word in &words {
                    if let Some(width) = border_width(word) {
                        line.0 = width;
                    } else if let Some(kind) = border_kind(word) {
                        line.1 = kind.to_owned();
                    } else if let Some(color) = color(word) {
                        line.2 = color;
                    }
                }
                for side in sides {
                    borders[side] = line.clone();
                }
            }
            "-width" => {
                let widths: Vec<f64> = words.iter().map(|word| border_width(word).unwrap_or(0.75)).collect();
                for side in sides {
                    if let Some(width) = four(&widths, side) {
                        borders[side].0 = *width;
                    }
                }
            }
            "-style" => {
                for side in sides {
                    if let Some(kind) = four(&words, side).and_then(|word| border_kind(word)) {
                        borders[side].1 = kind.to_owned();
                        if borders[side].0 == 0.0 && kind != "none" {
                            borders[side].0 = 0.75;
                        }
                    }
                }
            }
            "-color" => {
                for side in sides {
                    if let Some(color) = four(&words, side).and_then(|word| color(word)) {
                        borders[side].2 = color;
                    }
                }
            }
            _ => {}
        }
    }
    for (side, (width, kind, color)) in SIDES.iter().zip(&borders) {
        if kind == "none" || *width <= 0.0 {
            let _ = write!(css, "border-{side}:none;");
        } else {
            let _ = write!(css, "border-{side}:{:.2}pt {kind} {color};", width.clamp(0.25, 15.0));
        }
    }
    for (side, padding) in SIDES.iter().zip(paddings) {
        if let Some(padding) = padding.filter(|padding| *padding < 100.0) {
            let _ = write!(css, "padding-{side}:{:.2}pt;", padding.max(0.02));
        }
    }
}

/// The value CSS's one-to-four list gives side `side` (top, right, bottom, left).
fn four<T>(values: &[T], side: usize) -> Option<&T> {
    let index = match values.len() {
        0 => return None,
        1 => 0,
        2 => side % 2,
        3 => [0, 1, 2, 1][side],
        _ => side,
    };
    values.get(index)
}

/// The words of a value, with `rgb( … )` kept whole.
fn words(value: &str) -> Vec<String> {
    let mut words = vec![String::new()];
    let mut depth = 0;
    for character in value.chars() {
        match character {
            '(' => depth += 1,
            ')' => depth -= 1,
            _ => {}
        }
        if character.is_whitespace() && depth == 0 {
            words.push(String::new());
        } else if let Some(word) = words.last_mut() {
            word.push(character);
        }
    }
    words.retain(|word| !word.is_empty());
    words
}

fn border_width(word: &str) -> Option<f64> {
    match word {
        "thin" => Some(0.75),
        "medium" => Some(2.25),
        "thick" => Some(3.75),
        _ => length(word, 10.0).map(|width| width.max(0.0)),
    }
}

fn border_kind(word: &str) -> Option<&'static str> {
    Some(match word {
        "none" | "hidden" => "none",
        "solid" | "inset" | "outset" | "groove" | "ridge" => "solid",
        "dashed" | "dash-dot" | "dot-dash" => "dashed",
        "dotted" | "hairline" => "dotted",
        "double" => "double",
        _ => return None,
    })
}

// ───────────── Pictures ─────────────

/// The bytes and type of a picture the page carries itself: in a `data:` address, or in the
/// temporary file Hangul, Word and Excel write it to. Nothing is fetched from the network.
fn picture_data(source: &str) -> Option<(Vec<u8>, &'static str)> {
    let source = source.trim();
    let bytes = if let Some(rest) = source.strip_prefix("data:") {
        let (kind, data) = rest.split_once(',')?;
        if !kind.to_ascii_lowercase().ends_with("base64") {
            return None;
        }
        decode_base64(data)?
    } else {
        temporary_file(source)?
    };
    let kind = match bytes.as_slice() {
        [0x89, b'P', b'N', b'G', ..] => "png",
        [0xFF, 0xD8, ..] => "jpeg",
        [b'G', b'I', b'F', b'8', ..] => "gif",
        [b'B', b'M', ..] => "bmp",
        // A metafile (EMF, WMF) is drawn.
        _ => return crate::ole_insert::any_metafile_picture(&bytes).map(|png| (png, "png")),
    };
    Some((bytes, kind))
}

fn temporary_file(source: &str) -> Option<Vec<u8>> {
    use std::io::Read;
    let path = source.get(..5).filter(|scheme| scheme.eq_ignore_ascii_case("file:")).map_or(source, |_| source[5..].trim_start_matches('/'));
    let path = percent_decode(path);
    let bytes = path.as_bytes();
    if bytes.len() < 4 || !bytes[0].is_ascii_alphabetic() || bytes[1] != b':' {
        return None;
    }
    // Only where copying programs leave the pictures of a copy.
    let path = std::fs::canonicalize(path).ok()?;
    let folder = std::fs::canonicalize(std::env::temp_dir()).ok()?;
    if !path.starts_with(folder) {
        return None;
    }
    let file = std::fs::File::open(path).ok()?;
    let mut bytes = Vec::new();
    file.take(MAX_PICTURE + 1).read_to_end(&mut bytes).ok()?;
    (bytes.len() as u64 <= MAX_PICTURE && !bytes.is_empty()).then_some(bytes)
}

fn percent_decode(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut at = 0;
    while at < bytes.len() {
        let hex = (bytes[at] == b'%').then(|| bytes.get(at + 1..at + 3)).flatten()
            .and_then(|digits| std::str::from_utf8(digits).ok()).and_then(|digits| u8::from_str_radix(digits, 16).ok());
        out.push(hex.unwrap_or(bytes[at]));
        at += if hex.is_some() { 3 } else { 1 };
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn decode_base64(text: &str) -> Option<Vec<u8>> {
    let mut out = Vec::with_capacity(text.len() / 4 * 3);
    let (mut group, mut bits) = (0u32, 0);
    for byte in text.bytes() {
        let value = match byte {
            b'A'..=b'Z' => byte - b'A',
            b'a'..=b'z' => byte - b'a' + 26,
            b'0'..=b'9' => byte - b'0' + 52,
            b'+' | b'-' => 62,
            b'/' | b'_' => 63,
            b'=' => break,
            _ if byte.is_ascii_whitespace() => continue,
            _ => return None,
        };
        group = group << 6 | u32::from(value);
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((group >> bits) as u8);
        }
    }
    (!out.is_empty() && out.len() as u64 <= MAX_PICTURE).then_some(out)
}
