//! DAISY로 저장하기: a text-only DAISY 3 book (ANSI/NISO Z39.86-2005): the DTBook text, a SMIL file
//! that orders it, the NCX navigation and the OPF package, from a document's headings, paragraphs,
//! lists, tables, pictures with descriptions, notes and pages. Also the styles DAISY 스타일
//! 가져오기 adds, each standing for one DTBook element.

use std::fmt::Write as _;

use jueony_editor_native::Paragraph;
use jueony_editor_native::document_reading::{ReadingBlock, ReadingCell, ReadingContent, ReadingInline, ReadingParagraph, ReadingStyle};

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct DaisySettings {
    pub(crate) title: String,
    pub(crate) author: String,
    pub(crate) publisher: String,
    /// A language tag such as `ko`.
    pub(crate) language: String,
    pub(crate) pages: bool,
    pub(crate) pictures: bool,
    pub(crate) notes: bool,
    /// The deepest heading the navigation lists (1 to 6).
    pub(crate) depth: u8,
}

/// What is written beside the settings.
pub(crate) struct DaisyStamp {
    pub(crate) uid: String,
    /// YYYY-MM-DD.
    pub(crate) date: String,
    /// The file name without an extension; ASCII letters, digits, `-` and `_` only.
    pub(crate) name: String,
}

pub(crate) struct DaisyBook {
    pub(crate) files: Vec<(String, Vec<u8>)>,
    /// Pictures that could not go in as JPEG or PNG; their descriptions did.
    pub(crate) left_out: usize,
    /// Pictures without a description.
    pub(crate) undescribed: usize,
}

/// Where a page begins: the paragraph, the characters of it on the page before, and its number.
pub(crate) type PageStart = (Paragraph, usize, u32);

/// The styles of DAISY 스타일 가져오기, the DTBook elements they stand for and their 개요 수준.
const STYLES: [(&str, &str, Option<u8>); 18] = [
    ("DAISY 책 제목", "doctitle", None),
    ("DAISY 지은이", "docauthor", None),
    ("DAISY 제목 1", "h1", Some(1)),
    ("DAISY 제목 2", "h2", Some(2)),
    ("DAISY 제목 3", "h3", Some(3)),
    ("DAISY 제목 4", "h4", Some(4)),
    ("DAISY 제목 5", "h5", Some(5)),
    ("DAISY 제목 6", "h6", Some(6)),
    ("DAISY 본문", "p", None),
    ("DAISY 인용문", "blockquote", None),
    ("DAISY 시", "poem", None),
    ("DAISY 목록", "list", None),
    ("DAISY 사이드바", "sidebar", None),
    ("DAISY 제작자 주", "prodnote", None),
    ("DAISY 그림 설명", "caption", None),
    ("DAISY 주소", "address", None),
    ("DAISY 코드", "code", None),
    ("DAISY 쪽 번호", "pagenum", None),
];

/// The styles to add to a document.
pub(crate) fn styles() -> Vec<ReadingStyle> {
    const MM: i32 = 283;
    STYLES.iter().map(|(name, element, level)| ReadingStyle {
        name: (*name).to_owned(),
        english_name: format!("DAISY {element}"),
        level: *level,
        size: match (*element, *level) {
            ("doctitle", _) => Some(2200),
            (_, Some(level)) => Some(1800 - i32::from(level - 1) * 150),
            ("caption" | "pagenum", _) => Some(900),
            _ => None,
        },
        bold: level.is_some() || *element == "doctitle",
        italic: *element == "address",
        margin_left: match *element {
            "blockquote" | "poem" | "sidebar" | "prodnote" => 10 * MM,
            "list" | "code" => 5 * MM,
            _ => 0,
        },
        center: matches!(*element, "doctitle" | "docauthor" | "caption" | "pagenum"),
    }).collect()
}

fn style_element(style: &str) -> Option<&'static str> {
    STYLES.iter().find(|(name, _, _)| *name == style.trim()).map(|(_, element, _)| *element)
}

fn style_level(style: &str) -> Option<u8> {
    STYLES.iter().find(|(name, _, _)| *name == style.trim()).and_then(|(_, _, level)| *level)
}

fn escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for letter in text.chars() {
        match letter {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\t' | '\n' => out.push(' '),
            // XML 1.0 has no other control characters.
            _ if letter.is_control() || matches!(letter, '\u{FFFE}' | '\u{FFFF}') => {}
            _ => out.push(letter),
        }
    }
    out
}

struct NavPoint {
    level: u8,
    id: String,
    label: String,
}

struct Builder<'a> {
    content: &'a ReadingContent,
    settings: &'a DaisySettings,
    name: &'a str,
    text: String,
    /// What is read, in order: the element's ID, and whether it is a page number or a note mark.
    order: Vec<(String, Option<&'static str>)>,
    headings: Vec<NavPoint>,
    page_targets: Vec<(String, u32)>,
    pictures: Vec<(String, &'static str, Vec<u8>)>,
    /// The document's own level of every open `level` element.
    open: Vec<u8>,
    pages: std::iter::Peekable<std::vec::IntoIter<PageStart>>,
    /// Whether a `list` element is open.
    list: bool,
    left_out: usize,
    undescribed: usize,
}

impl Builder<'_> {
    /// The ID and the `id` and `smilref` attributes of the next element read.
    fn mark(&mut self, test: Option<&'static str>) -> (String, String) {
        let id = format!("t{}", self.order.len() + 1);
        self.order.push((id.clone(), test));
        let attributes = format!("id=\"{id}\" smilref=\"{}.smil#s_{id}\"", self.name);
        (id, attributes)
    }

    fn page(&mut self, number: u32) {
        let (id, attributes) = self.mark(Some("pagenum"));
        let _ = write!(self.text, "<pagenum {attributes} page=\"normal\">{number}</pagenum>");
        self.page_targets.push((id, number));
    }

    /// The page numbers due before character `reached` of `at`.
    fn due_pages(&mut self, at: Paragraph, reached: usize) {
        while let Some((_, _, number)) = self.pages.next_if(|(paragraph, start, _)| {
            (paragraph.section, paragraph.index, *start) <= (at.section, at.index, reached)
        }) {
            self.page(number);
        }
    }

    fn close_list(&mut self) {
        if std::mem::take(&mut self.list) {
            self.text.push_str("</list>\n");
        }
    }

    fn close_level(&mut self) {
        if self.open.pop().is_some() {
            let depth = self.open.len() + 1;
            let _ = writeln!(self.text, "</level{depth}>");
        }
    }

    /// Text before the first heading stands in a level of its own.
    fn ensure_level(&mut self) {
        if self.open.is_empty() {
            self.open.push(1);
            self.text.push_str("<level1>\n");
        }
    }

    /// The runs of `line`. With `paged`, a page that begins inside it is marked there.
    fn inlines(&mut self, line: &ReadingParagraph, paged: bool) {
        if !line.head.is_empty() {
            let head = escape(&line.head);
            let _ = write!(self.text, "{head} ");
        }
        let mut reached = 0;
        for inline in &line.inlines {
            match inline {
                ReadingInline::Text { text, bold, italic } => {
                    let letters: Vec<char> = text.chars().collect();
                    let (open, close) = match (*bold, *italic) {
                        (true, true) => ("<strong><em>", "</em></strong>"),
                        (true, false) => ("<strong>", "</strong>"),
                        (false, true) => ("<em>", "</em>"),
                        (false, false) => ("", ""),
                    };
                    let mut from = 0;
                    while from < letters.len() {
                        let next = match self.pages.peek() {
                            Some((at, start, _)) if paged && *at == line.at && *start > reached + from => Some(*start - reached),
                            _ => None,
                        };
                        let to = next.unwrap_or(letters.len()).min(letters.len());
                        let part = escape(&letters[from..to].iter().collect::<String>());
                        let _ = write!(self.text, "{open}{part}{close}");
                        from = to;
                        if paged && from < letters.len() {
                            self.due_pages(line.at, reached + from);
                        }
                    }
                    reached += letters.len();
                }
                ReadingInline::Equation(script) => {
                    let script = escape(script);
                    let _ = write!(self.text, "<span class=\"equation\">{script}</span>");
                }
                ReadingInline::Note(index) => {
                    let number = self.content.notes.get(*index).map(|note| note.number);
                    if let Some(number) = number.filter(|_| self.settings.notes) {
                        let target = index + 1;
                        let (_, attributes) = self.mark(Some("noteref"));
                        let _ = write!(self.text, "<noteref {attributes} idref=\"#note{target}\">{number}</noteref>");
                    }
                }
            }
        }
    }

    /// `line` as one `element`; returns its ID.
    fn element(&mut self, element: &str, line: &ReadingParagraph, paged: bool) -> String {
        let (id, attributes) = self.mark(None);
        let _ = write!(self.text, "<{element} {attributes}>");
        self.inlines(line, paged);
        let _ = writeln!(self.text, "</{element}>");
        id
    }

    fn heading(&mut self, level: u8, line: &ReadingParagraph) {
        while self.open.last().is_some_and(|open| *open >= level) {
            self.close_level();
        }
        // DTBook has six levels, with no gap between them.
        while self.open.len() >= 6 {
            self.close_level();
        }
        self.open.push(level);
        let depth = self.open.len();
        let _ = writeln!(self.text, "<level{depth}>");
        let id = self.element(&format!("h{depth}"), line, true);
        self.headings.push(NavPoint { level: depth as u8, id, label: plain(line).trim().to_owned() });
        // A page that begins with this heading belongs to the heading's own level.
        self.due_pages(line.at, 0);
    }

    /// `outer` tells the body's own paragraphs, which may be headings and carry page numbers.
    fn paragraph(&mut self, line: &ReadingParagraph, outer: bool) {
        let blank = plain(line).trim().is_empty() && !line.inlines.iter().any(|inline| matches!(inline, ReadingInline::Note(_)));
        let style = style_element(&line.style);
        if outer {
            let level = if style.is_some() { style_level(&line.style) } else { line.level };
            if let Some(level) = level.filter(|_| !blank) {
                self.close_list();
                return self.heading(level, line);
            }
            self.ensure_level();
            if line.list || style == Some("list") {
                if blank {
                    return;
                }
                if !self.list {
                    self.text.push_str("<list type=\"pl\">\n");
                    self.list = true;
                }
                self.text.push_str("<li>");
                self.due_pages(line.at, 0);
                self.element("lic", line, true);
                self.text.push_str("</li>\n");
                return;
            }
            self.close_list();
            self.due_pages(line.at, 0);
        }
        if blank {
            return;
        }
        match style {
            Some(element @ ("blockquote" | "sidebar" | "prodnote")) => {
                let kind = if element == "blockquote" { "" } else { " render=\"optional\"" };
                let _ = write!(self.text, "<{element}{kind}>");
                self.element("p", line, outer);
                let _ = writeln!(self.text, "</{element}>");
            }
            Some(element @ ("poem" | "address")) => {
                let _ = write!(self.text, "<{element}>");
                self.element("line", line, outer);
                let _ = writeln!(self.text, "</{element}>");
            }
            Some("code") => {
                let (_, attributes) = self.mark(None);
                let _ = write!(self.text, "<p {attributes}><code>");
                self.inlines(line, outer);
                self.text.push_str("</code></p>\n");
            }
            Some("pagenum") if outer && self.settings.pages => match plain(line).trim().parse() {
                Ok(number) => self.page(number),
                Err(_) => {
                    self.element("p", line, outer);
                }
            },
            Some("pagenum") => {}
            _ => {
                self.element("p", line, outer);
            }
        }
    }

    fn blocks(&mut self, blocks: &[ReadingBlock], outer: bool) {
        for block in blocks {
            if outer && !matches!(block, ReadingBlock::Paragraph(_)) {
                self.close_list();
                self.ensure_level();
            }
            match block {
                ReadingBlock::Paragraph(line) => self.paragraph(line, outer),
                ReadingBlock::Table { rows, caption } => self.table(rows, caption),
                ReadingBlock::Picture { description, data, caption, .. } => self.picture(description, data, caption),
                ReadingBlock::Box { description, blocks } if blocks.is_empty() => self.note_text(description),
                ReadingBlock::Box { blocks, .. } => {
                    self.text.push_str("<sidebar render=\"optional\">\n");
                    self.blocks(blocks, false);
                    self.text.push_str("</sidebar>\n");
                }
            }
        }
        if outer {
            self.close_list();
            self.ensure_level();
            self.due_pages(Paragraph { section: usize::MAX, index: usize::MAX }, usize::MAX);
        }
    }

    fn note_text(&mut self, text: &str) {
        let text = escape(text.trim());
        if text.is_empty() {
            return;
        }
        let (_, attributes) = self.mark(None);
        let _ = writeln!(self.text, "<prodnote render=\"optional\"><p {attributes}>{text}</p></prodnote>");
    }

    fn table(&mut self, rows: &[Vec<ReadingCell>], caption: &[ReadingBlock]) {
        if rows.iter().all(Vec::is_empty) {
            return;
        }
        self.text.push_str("<table>\n");
        if has_text(caption) {
            self.text.push_str("<caption>");
            self.blocks(caption, false);
            self.text.push_str("</caption>\n");
        }
        for row in rows.iter().filter(|row| !row.is_empty()) {
            self.text.push_str("<tr>");
            for cell in row {
                let element = if cell.header { "th" } else { "td" };
                let _ = write!(self.text, "<{element}");
                if cell.col_span > 1 {
                    let _ = write!(self.text, " colspan=\"{}\"", cell.col_span);
                }
                if cell.row_span > 1 {
                    let _ = write!(self.text, " rowspan=\"{}\"", cell.row_span);
                }
                self.text.push('>');
                self.blocks(&cell.blocks, false);
                let _ = write!(self.text, "</{element}>");
            }
            self.text.push_str("</tr>\n");
        }
        self.text.push_str("</table>\n");
    }

    fn picture(&mut self, description: &str, data: &[u8], caption: &[ReadingBlock]) {
        let description = description.trim();
        if description.is_empty() {
            self.undescribed += 1;
        }
        let shown = if description.is_empty() { "그림" } else { description };
        let Some((suffix, media)) = picture_kind(data).filter(|_| self.settings.pictures) else {
            self.left_out += usize::from(self.settings.pictures);
            self.note_text(shown);
            return self.blocks(caption, false);
        };
        let file = format!("image{:03}.{suffix}", self.pictures.len() + 1);
        let (id, attributes) = self.mark(None);
        let alt = escape(shown);
        let _ = write!(self.text, "<imggroup><img {attributes} src=\"{file}\" alt=\"{alt}\"/>");
        if has_text(caption) {
            let _ = write!(self.text, "<caption imgref=\"{id}\">");
            self.blocks(caption, false);
            self.text.push_str("</caption>");
        }
        self.text.push_str("</imggroup>\n");
        self.pictures.push((file, media, data.to_vec()));
    }
}

/// The picture types a DAISY 3 book may hold, from the file's first bytes.
fn picture_kind(data: &[u8]) -> Option<(&'static str, &'static str)> {
    if data.starts_with(b"\x89PNG\r\n\x1a\n") {
        Some(("png", "image/png"))
    } else if data.starts_with(&[0xFF, 0xD8, 0xFF]) {
        Some(("jpg", "image/jpeg"))
    } else {
        None
    }
}

fn plain(line: &ReadingParagraph) -> String {
    let text: String = line.inlines.iter().filter_map(|inline| match inline {
        ReadingInline::Text { text, .. } => Some(text.as_str()),
        ReadingInline::Equation(script) => Some(script.as_str()),
        ReadingInline::Note(_) => None,
    }).collect();
    if line.head.is_empty() { text } else { format!("{} {text}", line.head) }
}

fn has_text(blocks: &[ReadingBlock]) -> bool {
    blocks.iter().any(|block| match block {
        ReadingBlock::Paragraph(line) => !plain(line).trim().is_empty(),
        _ => true,
    })
}

/// The text of the first paragraph in the style standing for `element`.
pub(crate) fn styled_text(content: &ReadingContent, element: &str) -> Option<String> {
    content.blocks.iter().find_map(|block| match block {
        ReadingBlock::Paragraph(line) if style_element(&line.style) == Some(element) => Some(plain(line).trim().to_owned()),
        _ => None,
    }).filter(|text| !text.is_empty())
}

/// The navigation points, each holding the deeper ones after it.
fn nav_points(points: &[NavPoint], name: &str, play: &mut usize, out: &mut String) {
    let mut index = 0;
    while let Some(point) = points.get(index) {
        let inside = points[index + 1..].iter().take_while(|next| next.level > point.level).count();
        *play += 1;
        let (order, level, label, id) = (*play, point.level, escape(&point.label), &point.id);
        let _ = write!(
            out,
            "<navPoint id=\"nav{order}\" playOrder=\"{order}\" class=\"h{level}\"><navLabel><text>{label}</text></navLabel><content src=\"{name}.smil#s_{id}\"/>"
        );
        nav_points(&points[index + 1..index + 1 + inside], name, play, out);
        out.push_str("</navPoint>\n");
        index += 1 + inside;
    }
}

/// The elements a reader may turn off, and what they are.
const TESTS: [(&str, &str); 2] = [("pagenum", "PAGE_NUMBER"), ("noteref", "NOTE_REFERENCE")];

const CSS: &str = "dtbook { font-family: sans-serif; line-height: 1.6; }
doctitle { display: block; font-size: 2em; font-weight: bold; text-align: center; }
pagenum { display: block; text-align: right; color: #555; }
table { border-collapse: collapse; }
td, th { border: 1px solid #888; padding: 0.2em 0.5em; }
sidebar, prodnote { display: block; border: 1px solid #aaa; padding: 0.5em; }
";

fn meta(name: &str, content: &str) -> String {
    format!("<meta name=\"{name}\" content=\"{content}\"/>\n")
}

/// The book's files.
pub(crate) fn build(content: &ReadingContent, pages: Vec<PageStart>, settings: &DaisySettings, stamp: &DaisyStamp) -> DaisyBook {
    let name = stamp.name.as_str();
    // Page numbers typed in the DAISY 쪽 번호 style take the place of the document's own.
    let pages = if settings.pages && styled_text(content, "pagenum").is_none() { pages } else { Vec::new() };
    let mut builder = Builder {
        content, settings, name,
        text: String::new(), order: Vec::new(), headings: Vec::new(), page_targets: Vec::new(), pictures: Vec::new(), open: Vec::new(),
        pages: pages.into_iter().peekable(), list: false, left_out: 0, undescribed: 0,
    };
    let title = escape(settings.title.trim());
    let author = escape(settings.author.trim());
    let publisher = escape(settings.publisher.trim());
    let language = escape(settings.language.trim());
    let uid = escape(&stamp.uid);
    let date = escape(&stamp.date);

    let (title_id, title_mark) = builder.mark(None);
    let author_mark = (!author.is_empty()).then(|| builder.mark(None).1);
    let front = builder.order.len();
    builder.blocks(&content.blocks, true);
    if builder.order.len() == front {
        // A level needs something in it.
        let (_, attributes) = builder.mark(None);
        let _ = writeln!(builder.text, "<p {attributes}>{title}</p>");
    }
    while !builder.open.is_empty() {
        builder.close_level();
    }
    let body = std::mem::take(&mut builder.text);
    if settings.notes {
        for (index, note) in content.notes.iter().enumerate() {
            let target = index + 1;
            let class = if note.endnote { "endnote" } else { "footnote" };
            let _ = write!(builder.text, "<note id=\"note{target}\" class=\"{class}\">");
            let before = builder.order.len();
            builder.blocks(&note.blocks, false);
            if builder.order.len() == before {
                let (_, attributes) = builder.mark(None);
                let number = note.number;
                let _ = write!(builder.text, "<p {attributes}>{number}</p>");
            }
            builder.text.push_str("</note>\n");
        }
    }
    let notes = std::mem::take(&mut builder.text);
    let Builder { order, headings, page_targets, pictures, left_out, undescribed, .. } = builder;

    let mut book = String::from(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<!DOCTYPE dtbook PUBLIC \"-//NISO//DTD dtbook 2005-3//EN\" \"http://www.daisy.org/z3986/2005/dtbook-2005-3.dtd\">\n",
    );
    let _ = write!(
        book,
        "<?xml-stylesheet type=\"text/css\" href=\"{name}.css\"?>\n<dtbook xmlns=\"http://www.daisy.org/z3986/2005/dtbook/\" version=\"2005-3\" xml:lang=\"{language}\">\n<head>\n"
    );
    book.push_str(&meta("dtb:uid", &uid));
    book.push_str(&meta("dc:Title", &title));
    let _ = write!(book, "</head>\n<book>\n<frontmatter>\n<doctitle {title_mark}>{title}</doctitle>\n");
    if let Some(mark) = &author_mark {
        let _ = writeln!(book, "<docauthor {mark}>{author}</docauthor>");
    }
    let _ = write!(book, "</frontmatter>\n<bodymatter>\n{body}</bodymatter>\n");
    if !notes.is_empty() {
        let _ = write!(book, "<rearmatter>\n<level1 class=\"notes\">\n{notes}</level1>\n</rearmatter>\n");
    }
    book.push_str("</book>\n</dtbook>\n");

    let mut smil = String::from(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<!DOCTYPE smil PUBLIC \"-//NISO//DTD dtbsmil 2005-2//EN\" \"http://www.daisy.org/z3986/2005/dtbsmil-2005-2.dtd\">\n<smil xmlns=\"http://www.w3.org/2001/SMIL20/\">\n<head>\n",
    );
    smil.push_str(&meta("dtb:uid", &uid));
    smil.push_str(&meta("dtb:generator", "Jueony"));
    smil.push_str(&meta("dtb:totalElapsedTime", "0:00:00"));
    smil.push_str("<customAttributes>\n");
    for (test, _) in TESTS {
        let _ = writeln!(smil, "<customTest id=\"{test}\" defaultState=\"true\" override=\"visible\"/>");
    }
    smil.push_str("</customAttributes>\n</head>\n<body>\n<seq id=\"main\">\n");
    for (id, test) in &order {
        let test = test.map(|test| format!(" customTest=\"{test}\"")).unwrap_or_default();
        let _ = writeln!(smil, "<par id=\"s_{id}\"{test}><text src=\"{name}.xml#{id}\"/></par>");
    }
    smil.push_str("</seq>\n</body>\n</smil>\n");

    let depth = settings.depth.clamp(1, 6);
    let mut listed: Vec<NavPoint> = headings.into_iter().filter(|point| point.level <= depth).collect();
    if listed.is_empty() {
        listed.push(NavPoint { level: 1, id: title_id, label: settings.title.clone() });
    }
    let deepest = listed.iter().map(|point| point.level).max().unwrap_or(1);
    let last_page = page_targets.iter().map(|(_, number)| *number).max().unwrap_or(0);
    let mut ncx = String::from(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<!DOCTYPE ncx PUBLIC \"-//NISO//DTD ncx 2005-1//EN\" \"http://www.daisy.org/z3986/2005/ncx-2005-1.dtd\">\n",
    );
    let _ = write!(ncx, "<ncx xmlns=\"http://www.daisy.org/z3986/2005/ncx/\" version=\"2005-1\" xml:lang=\"{language}\">\n<head>\n");
    for (test, structure) in TESTS {
        let _ = writeln!(ncx, "<smilCustomTest id=\"{test}\" defaultState=\"true\" override=\"visible\" bookStruct=\"{structure}\"/>");
    }
    ncx.push_str(&meta("dtb:uid", &uid));
    ncx.push_str(&meta("dtb:depth", &deepest.to_string()));
    ncx.push_str(&meta("dtb:generator", "Jueony"));
    ncx.push_str(&meta("dtb:totalPageCount", &page_targets.len().to_string()));
    ncx.push_str(&meta("dtb:maxPageNumber", &last_page.to_string()));
    let _ = write!(ncx, "</head>\n<docTitle><text>{title}</text></docTitle>\n");
    if !author.is_empty() {
        let _ = writeln!(ncx, "<docAuthor><text>{author}</text></docAuthor>");
    }
    ncx.push_str("<navMap>\n");
    let mut play = 0;
    nav_points(&listed, name, &mut play, &mut ncx);
    ncx.push_str("</navMap>\n");
    if !page_targets.is_empty() {
        ncx.push_str("<pageList>\n");
        for (id, number) in &page_targets {
            play += 1;
            let _ = writeln!(
                ncx,
                "<pageTarget id=\"page{play}\" type=\"normal\" value=\"{number}\" playOrder=\"{play}\"><navLabel><text>{number}</text></navLabel><content src=\"{name}.smil#s_{id}\"/></pageTarget>"
            );
        }
        ncx.push_str("</pageList>\n");
    }
    ncx.push_str("</ncx>\n");

    let mut opf = String::from(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<!DOCTYPE package PUBLIC \"+//ISBN 0-9673008-1-9//DTD OEB 1.2 Package//EN\" \"http://openebook.org/dtds/oeb-1.2/oebpkg12.dtd\">\n<package xmlns=\"http://openebook.org/namespaces/oeb-package/1.0/\" unique-identifier=\"uid\">\n<metadata>\n<dc-metadata xmlns:dc=\"http://purl.org/dc/elements/1.1/\">\n",
    );
    let _ = writeln!(opf, "<dc:Identifier id=\"uid\">{uid}</dc:Identifier>\n<dc:Title>{title}</dc:Title>");
    if !author.is_empty() {
        let _ = writeln!(opf, "<dc:Creator>{author}</dc:Creator>");
    }
    let publisher = if publisher.is_empty() { "Jueony".to_owned() } else { publisher };
    let _ = write!(
        opf,
        "<dc:Publisher>{publisher}</dc:Publisher>\n<dc:Date>{date}</dc:Date>\n<dc:Language>{language}</dc:Language>\n<dc:Format>ANSI/NISO Z39.86-2005</dc:Format>\n</dc-metadata>\n<x-metadata>\n"
    );
    opf.push_str(&meta("dtb:multimediaType", "textNCX"));
    opf.push_str(&meta("dtb:multimediaContent", if pictures.is_empty() { "text" } else { "text,image" }));
    opf.push_str(&meta("dtb:totalTime", "0:00:00"));
    opf.push_str("</x-metadata>\n</metadata>\n<manifest>\n");
    for (id, suffix, media) in [
        ("opf", "opf", "text/xml"), ("text", "xml", "application/x-dtbook+xml"), ("ncx", "ncx", "application/x-dtbncx+xml"),
        ("smil", "smil", "application/smil"), ("css", "css", "text/css"),
    ] {
        let _ = writeln!(opf, "<item id=\"{id}\" href=\"{name}.{suffix}\" media-type=\"{media}\"/>");
    }
    for (index, (file, media, _)) in pictures.iter().enumerate() {
        let _ = writeln!(opf, "<item id=\"image{index}\" href=\"{file}\" media-type=\"{media}\"/>");
    }
    opf.push_str("</manifest>\n<spine><itemref idref=\"smil\"/></spine>\n</package>\n");

    let mut files = vec![
        (format!("{name}.xml"), book.into_bytes()),
        (format!("{name}.smil"), smil.into_bytes()),
        (format!("{name}.ncx"), ncx.into_bytes()),
        (format!("{name}.opf"), opf.into_bytes()),
        (format!("{name}.css"), CSS.as_bytes().to_vec()),
    ];
    files.extend(pictures.into_iter().map(|(file, _, data)| (file, data)));
    DaisyBook { files, left_out, undescribed }
}

/// Writes the book into `folder`, which must not exist yet; a failure leaves nothing behind.
pub(crate) fn write(book: &DaisyBook, folder: &std::path::Path) -> std::io::Result<()> {
    std::fs::create_dir(folder)?;
    let written = book.files.iter().try_for_each(|(name, data)| std::fs::write(folder.join(name), data));
    if written.is_err() {
        for (name, _) in &book.files {
            let _ = std::fs::remove_file(folder.join(name));
        }
        let _ = std::fs::remove_dir(folder);
    }
    written
}
