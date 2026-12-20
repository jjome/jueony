//! A [`Flow`] written as one web page, its pictures inside it.
use std::fmt::Write as _;

use super::flow::*;
use super::images;

struct Writer<'a> {
    flow: &'a Flow,
    out: String,
    notes: Vec<(String, String)>,
    lists: Vec<(usize, u8)>,
    /// The picture files written beside the page; None when the pictures are inside it.
    beside: Option<Beside>,
    /// The memos whose text is going out, and those that go beside the paragraph being written.
    memos: Vec<u32>,
    asides: String,
}

/// The pictures of a page in files of their own.
struct Beside {
    /// The folder as the page names it.
    folder: String,
    files: Vec<(String, Vec<u8>)>,
}

impl Beside {
    /// The address of a picture; one that is shown again keeps its file.
    fn address(&mut self, data: Vec<u8>, extension: &str) -> String {
        let place = self.files.iter().position(|(_, kept)| *kept == data).unwrap_or_else(|| {
            self.files.push((format!("image{}.{extension}", self.files.len() + 1), data));
            self.files.len() - 1
        });
        format!("{}/{}", self.folder, self.files[place].0)
    }
}

pub fn write(flow: &Flow) -> String {
    write_page(flow, None).out
}

/// The page with its pictures as files for `folder`, which lies beside it: the page and each
/// file's name and bytes.
pub fn write_beside(flow: &Flow, folder: &str) -> (String, Vec<(String, Vec<u8>)>) {
    let writer = write_page(flow, Some(Beside { folder: address_part(folder), files: Vec::new() }));
    (writer.out, writer.beside.map(|beside| beside.files).unwrap_or_default())
}

/// A folder's name as part of a web address.
fn address_part(name: &str) -> String {
    let mut out = String::with_capacity(name.len());
    for byte in name.bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.' | b'~') {
            out.push(char::from(byte));
        } else {
            let _ = write!(out, "%{byte:02X}");
        }
    }
    out
}

fn write_page(flow: &Flow, beside: Option<Beside>) -> Writer<'_> {
    let mut writer = Writer { flow, out: String::new(), notes: Vec::new(), lists: Vec::new(), beside, memos: Vec::new(), asides: String::new() };
    let page = flow.sections.first().map(|section| section.page.clone()).unwrap_or_default();
    let base = flow.sections.iter().flat_map(|section| &section.blocks).find_map(|block| match block {
        Block::Paragraph(paragraph) if !paragraph.is_empty() => Some(paragraph.look.clone()),
        _ => None,
    }).unwrap_or_default();
    let _ = write!(writer.out, concat!(
        "<!DOCTYPE html>\n<html lang=\"ko\">\n<head>\n<meta charset=\"utf-8\">\n<meta name=\"generator\" content=\"Jueony\">\n",
        "<meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">\n<title>{}</title>\n<style>\n",
        "@page {{ size: {}mm {}mm; margin: {}mm {}mm {}mm {}mm; }}\n",
        "body {{ max-width: {}pt; margin: 24pt auto; padding: 0 12pt; font-family: {}; font-size: {}pt; line-height: 1.6; color: #000; }}\n",
        "p, li {{ margin: 0; white-space: pre-wrap; min-height: 1em; }}\nul, ol {{ margin: 0; padding: 0; }}\n",
        "h1, h2, h3, h4, h5, h6 {{ margin: 0; font-size: inherit; font-weight: inherit; white-space: pre-wrap; }}\n",
        "table {{ border-collapse: collapse; }}\ntd, th {{ font-weight: inherit; text-align: inherit; }}\n",
        "img {{ max-width: 100%; }}\n.note {{ font-size: 0.8em; vertical-align: super; text-decoration: none; }}\n",
        "aside.memo {{ margin: 2pt 0 2pt 2em; padding: 2pt 6pt; border-left: 3px solid #e0b000; background: #fff8dc; font-size: 0.85em; }}\n",
        "section.columns {{ column-fill: balance; }}\n</style>\n</head>\n<body>\n",
    ),
        escape(if flow.title.is_empty() { "문서" } else { &flow.title }), millimetres(page.width), millimetres(page.height),
        millimetres(page.top), millimetres(page.right), millimetres(page.bottom), millimetres(page.left),
        points(page.text_width()), families(&base), points(base.size),
    );
    for section in &flow.sections {
        for (kind, blocks) in &section.headers {
            writer.area("header", *kind, blocks);
        }
        let columns = section.page.columns > 1;
        if columns {
            let _ = writeln!(writer.out, "<section class=\"columns\" style=\"column-count:{};column-gap:{}pt\">", section.page.columns, points(section.page.column_gap));
        } else {
            writer.out.push_str("<section>\n");
        }
        writer.blocks(&section.blocks);
        writer.out.push_str("</section>\n");
        for (kind, blocks) in &section.footers {
            writer.area("footer", *kind, blocks);
        }
    }
    if !writer.notes.is_empty() {
        writer.out.push_str("<hr>\n<section class=\"notes\">\n");
        for (id, text) in std::mem::take(&mut writer.notes) {
            let _ = writeln!(writer.out, "<div id=\"{id}\">{text}</div>");
        }
        writer.out.push_str("</section>\n");
    }
    writer.out.push_str("</body>\n</html>\n");
    writer
}

fn points(length: i32) -> String {
    let text = format!("{:.2}", f64::from(length) / 100.0);
    text.trim_end_matches('0').trim_end_matches('.').to_owned()
}

fn millimetres(length: i32) -> String {
    format!("{:.1}", f64::from(length) / MM)
}

fn families(look: &TextLook) -> String {
    let mut names = vec![look.latin_font.as_str()];
    if look.font != look.latin_font {
        names.push(&look.font);
    }
    let mut text: Vec<String> = names.into_iter().map(|name| format!("'{}'", name.replace(['\'', '"', '<', '>', '&', '\\', ';'], ""))).collect();
    text.push("'Malgun Gothic', sans-serif".into());
    text.join(", ")
}

fn letter_style(look: &TextLook) -> String {
    let mut style = format!("font-family:{};font-size:{}pt", families(look), points(if look.superscript || look.subscript { look.size * 2 / 3 } else { look.size }));
    if look.bold { style.push_str(";font-weight:bold"); }
    if look.italic { style.push_str(";font-style:italic"); }
    if look.color != 0 { let _ = write!(style, ";color:{}", css_color(look.color)); }
    if let Some(shade) = look.shade { let _ = write!(style, ";background-color:{}", css_color(shade)); }
    let mut lines = Vec::new();
    if look.underline != Underline::None { lines.push("underline"); }
    if look.strike { lines.push("line-through"); }
    if !lines.is_empty() {
        let _ = write!(style, ";text-decoration:{}", lines.join(" "));
        match look.underline {
            Underline::Double => style.push_str(" double"),
            Underline::Dotted => style.push_str(" dotted"),
            Underline::Dashed => style.push_str(" dashed"),
            Underline::Wave => style.push_str(" wavy"),
            _ => {}
        }
        if let Some(color) = look.underline_color.filter(|color| *color != look.color && !look.strike) { let _ = write!(style, " {}", css_color(color)); }
    }
    if look.superscript { style.push_str(";vertical-align:super"); }
    if look.subscript { style.push_str(";vertical-align:sub"); }
    if look.spacing != 0 { let _ = write!(style, ";letter-spacing:{:.3}em", f64::from(look.spacing) / 100.0); }
    if look.ratio != 100 { let _ = write!(style, ";font-stretch:{}%", look.ratio); }
    if look.shadow { style.push_str(";text-shadow:1px 1px 1px #b2b2b2"); }
    if look.outline { style.push_str(";-webkit-text-stroke:0.5px currentColor;-webkit-text-fill-color:transparent"); }
    style
}

fn border_style(name: &str, edge: &Edge) -> String {
    let kind = match edge.kind {
        EdgeKind::None => return format!("border-{name}:none"),
        EdgeKind::Solid => "solid", EdgeKind::Dash => "dashed", EdgeKind::Dot => "dotted", EdgeKind::Double => "double",
    };
    let least = if edge.kind == EdgeKind::Double { 2.25 } else { 0.5 };
    format!("border-{name}:{:.2}pt {kind} {}", (f64::from(edge.width) / 100.0 * 72.0 / 25.4).max(least), css_color(edge.color))
}

fn paragraph_style(paragraph: &FlowParagraph, list: bool) -> String {
    let look = &paragraph.style;
    let mut style = match look.align {
        Align::Justify => "text-align:justify".to_owned(), Align::Left => "text-align:left".into(), Align::Center => "text-align:center".into(),
        Align::Right => "text-align:right".into(), Align::Distribute => "text-align:justify;text-align-last:justify".into(),
    };
    // A hanging indent hangs to the left of the paragraph's own edge, as Hangul measures it.
    let left = look.left + (-look.indent).max(0);
    for (name, value) in [("margin-left", left), ("margin-right", look.right), ("margin-top", look.before), ("margin-bottom", look.after)] {
        if value != 0 { let _ = write!(style, ";{name}:{}pt", points(value)); }
    }
    if look.indent != 0 && !list { let _ = write!(style, ";text-indent:{}pt", points(look.indent)); }
    match look.line {
        LineSpacing::Percent(percent) if percent != 160 => { let _ = write!(style, ";line-height:{:.2}", f64::from(percent) / 100.0); }
        LineSpacing::Percent(_) => {}
        LineSpacing::Fixed(height) | LineSpacing::AtLeast(height) => { let _ = write!(style, ";line-height:{}pt", points(height)); }
        LineSpacing::Between(gap) => { let _ = write!(style, ";line-height:{}pt", points(paragraph.size() + gap)); }
    }
    if paragraph.page_break || look.page_break_before { style.push_str(";page-break-before:always"); }
    if paragraph.column_break { style.push_str(";break-before:column"); }
    if look.keep_with_next { style.push_str(";page-break-after:avoid"); }
    if look.keep_lines { style.push_str(";page-break-inside:avoid"); }
    if let Some(fill) = look.fill { let _ = write!(style, ";background-color:{}", css_color(fill)); }
    if look.borders.iter().any(Edge::shown) {
        for (name, edge) in ["left", "right", "top", "bottom"].into_iter().zip(&look.borders) {
            style.push(';');
            style.push_str(&border_style(name, edge));
        }
    }
    style
}

impl Writer<'_> {
    fn area(&mut self, tag: &str, kind: PageKind, blocks: &[Block]) {
        let pages = match kind { PageKind::Both => "both", PageKind::Even => "even", PageKind::Odd => "odd" };
        let _ = writeln!(self.out, "<{tag} data-pages=\"{pages}\">");
        self.blocks(blocks);
        let _ = writeln!(self.out, "</{tag}>");
    }

    fn close_lists(&mut self, keep: usize) {
        while self.lists.len() > keep {
            let (list, level) = self.lists.pop().unwrap_or_default();
            self.out.push_str(if self.ordered(list, level) { "</ol>\n" } else { "</ul>\n" });
        }
    }

    fn ordered(&self, list: usize, level: u8) -> bool {
        self.flow.lists.get(list).and_then(|list| list.level(level)).is_some_and(|level| level.bullet.is_none())
    }

    fn blocks(&mut self, blocks: &[Block]) {
        let outer = std::mem::take(&mut self.lists);
        for block in blocks {
            match block {
                Block::Paragraph(paragraph) => self.paragraph(paragraph),
                Block::Table(table) => {
                    self.close_lists(0);
                    self.table(table);
                }
            }
        }
        self.close_lists(0);
        self.lists = outer;
    }

    fn paragraph(&mut self, paragraph: &FlowParagraph) {
        let style = escape(&paragraph_style(paragraph, paragraph.list.is_some()));
        let tag = match (&paragraph.list, paragraph.outline) {
            (Some(mark), _) => {
                while self.lists.last().is_some_and(|(list, level)| *list != mark.list || *level > mark.level) {
                    self.close_lists(self.lists.len() - 1);
                }
                if self.lists.last().is_none_or(|(_, level)| *level < mark.level) {
                    let ordered = self.ordered(mark.list, mark.level);
                    let _ = writeln!(self.out, "<{} style=\"padding-left:1.8em\">", if ordered { "ol" } else { "ul" });
                    self.lists.push((mark.list, mark.level));
                }
                let marker: String = mark.marker.chars().filter(|letter| !matches!(letter, '"' | '\\' | '\n')).collect();
                let value = if self.ordered(mark.list, mark.level) { format!(" value=\"{}\"", mark.number) } else { String::new() };
                let _ = write!(self.out, "<li{value} style=\"list-style-type:{};{style}\">", escape(&format!("\"{marker} \"")));
                "li".to_owned()
            }
            (None, Some(level)) => {
                self.close_lists(0);
                let tag = format!("h{}", level.min(5) + 1);
                let _ = write!(self.out, "<{tag} style=\"{style}\">");
                tag
            }
            (None, None) => {
                self.close_lists(0);
                let _ = write!(self.out, "<p style=\"{style}\">");
                "p".into()
            }
        };
        let outer = std::mem::take(&mut self.asides);
        self.inlines(&paragraph.inlines, &paragraph.look);
        let asides = std::mem::replace(&mut self.asides, outer);
        // A paragraph cannot hold an aside, and a list can hold one only in an item.
        let _ = if tag == "li" { writeln!(self.out, "{asides}</li>") } else { writeln!(self.out, "</{tag}>{asides}") };
    }

    fn inlines(&mut self, inlines: &[Inline], look: &TextLook) {
        let mut links = 0;
        if inlines.is_empty() {
            let _ = write!(self.out, "<span style=\"font-size:{}pt\"><br></span>", points(look.size));
        }
        for inline in inlines {
            match inline {
                Inline::Text(text, look) => {
                    let marked = if self.memos.is_empty() { "" } else { ";border-bottom:2px dotted #e0b000" };
                    let _ = write!(self.out, "<span style=\"{}{marked}\">{}</span>", escape(&letter_style(look)), escape(text));
                }
                Inline::Tab(_) => self.out.push_str("<span style=\"white-space:pre\">&#9;</span>"),
                Inline::LineBreak(_) => self.out.push_str("<br>"),
                Inline::Picture(picture) => self.picture(picture),
                Inline::LinkStart(target) => {
                    links += 1;
                    let _ = write!(self.out, "<a href=\"{}\">", escape(target));
                }
                Inline::LinkEnd => if links > 0 {
                    links -= 1;
                    self.out.push_str("</a>");
                },
                Inline::Note { end, blocks, .. } => {
                    let number = self.notes.len() + 1;
                    let prefix = if *end { "en" } else { "fn" };
                    let id = format!("{prefix}{number}");
                    let outside = std::mem::take(&mut self.out);
                    self.notes.push((id.clone(), String::new()));
                    self.blocks(blocks);
                    let inside = std::mem::replace(&mut self.out, outside);
                    self.notes[number - 1].1 = format!("<a class=\"note\" href=\"#{id}-ref\">{number})</a> {inside}");
                    let _ = write!(self.out, "<a class=\"note\" id=\"{id}-ref\" href=\"#{id}\">{number})</a>");
                }
                Inline::PageNumber(_) | Inline::PageCount(_) => self.out.push_str("<span class=\"page-number\"></span>"),
                Inline::Bookmark(name) => { let _ = write!(self.out, "<a id=\"{}\"></a>", escape(name)); }
                Inline::MemoStart(memo) => {
                    let id = memo.id;
                    let _ = write!(self.out, "<span class=\"note\" id=\"memo{id}-ref\">[메모 {id}]</span>");
                    let outside = std::mem::take(&mut self.out);
                    self.blocks(&memo.blocks);
                    let inside = std::mem::replace(&mut self.out, outside);
                    let by = if memo.author.is_empty() { String::new() } else { format!(" {}", escape(&memo.author)) };
                    let _ = write!(self.asides, "\n<aside class=\"memo\" id=\"memo{id}\"><b>메모 {id}{by}</b>\n{inside}</aside>");
                    self.memos.push(id);
                }
                Inline::MemoEnd(id) => self.memos.retain(|open| open != id),
            }
        }
        for _ in 0..links { self.out.push_str("</a>"); }
    }

    fn picture(&mut self, picture: &FlowPicture) {
        let Some((data, extension)) = self.flow.images.get(picture.image).and_then(|image| images::for_web(image, picture.crop)) else { return };
        let float = match picture.place {
            Some(place) if place.wrap == Wrap::Square => if place.x > 8000 { ";float:right;margin:0 0 6pt 6pt" } else { ";float:left;margin:0 6pt 6pt 0" },
            Some(_) => ";display:block",
            None => "",
        };
        let source = match &mut self.beside {
            Some(beside) => beside.address(data, &extension),
            None => format!("data:{};base64,{}", super::hwpx_write::media_type(&extension), base64(&data)),
        };
        if let Some(link) = &picture.link { let _ = write!(self.out, "<a href=\"{}\">", escape(link)); }
        let _ = write!(self.out, "<img alt=\"{}\" style=\"width:{}pt;height:{}pt{float}\" src=\"{source}\">",
            escape(&picture.description), points(picture.width), points(picture.height));
        if picture.link.is_some() { self.out.push_str("</a>"); }
    }

    fn table(&mut self, table: &FlowTable) {
        let side = match table.align { Align::Center => "margin-left:auto;margin-right:auto;", Align::Right => "margin-left:auto;", _ => "" };
        let _ = writeln!(self.out, "<table style=\"{side}width:{}pt\">", points(table.width()));
        if !table.caption.is_empty() {
            let _ = write!(self.out, "<caption style=\"caption-side:{};text-align:left\">", if table.caption_above { "top" } else { "bottom" });
            self.blocks(&table.caption);
            self.out.push_str("</caption>\n");
        }
        self.out.push_str("<colgroup>");
        for width in &table.columns { let _ = write!(self.out, "<col style=\"width:{}pt\">", points(*width)); }
        self.out.push_str("</colgroup>\n");
        for row in 0..table.rows {
            self.out.push_str("<tr>");
            for cell in table.row_cells(row) {
                let tag = if cell.header { "th" } else { "td" };
                let _ = write!(self.out, "<{tag}");
                if cell.column_span > 1 { let _ = write!(self.out, " colspan=\"{}\"", cell.column_span); }
                if cell.row_span > 1 { let _ = write!(self.out, " rowspan=\"{}\"", cell.row_span); }
                let vertical = match cell.vertical { CellAlign::Top => "top", CellAlign::Center => "middle", CellAlign::Bottom => "bottom" };
                // Hangul 2024 takes a column's width from its cells only.
                let width: i32 = table.columns.iter().skip(usize::from(cell.column)).take(usize::from(cell.column_span.max(1))).sum();
                let _ = write!(self.out, " style=\"box-sizing:border-box;width:{}pt;vertical-align:{vertical};height:{}pt;padding:{}pt {}pt {}pt {}pt", points(width), points(cell.height),
                    points(cell.margins[2]), points(cell.margins[1]), points(cell.margins[3]), points(cell.margins[0]));
                for (name, edge) in ["left", "right", "top", "bottom"].into_iter().zip(&cell.borders) {
                    let _ = write!(self.out, ";{}", border_style(name, edge));
                }
                if let Some(fill) = cell.fill { let _ = write!(self.out, ";background-color:{}", css_color(fill)); }
                self.out.push_str("\">");
                self.blocks(&cell.blocks);
                let _ = write!(self.out, "</{tag}>");
            }
            self.out.push_str("</tr>\n");
        }
        self.out.push_str("</table>\n");
    }
}

pub fn base64(bytes: &[u8]) -> String {
    const LETTERS: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for part in bytes.chunks(3) {
        let value = u32::from(part[0]) << 16 | u32::from(part.get(1).copied().unwrap_or(0)) << 8 | u32::from(part.get(2).copied().unwrap_or(0));
        for place in 0..4 {
            out.push(if place <= part.len() { LETTERS[(value >> (18 - place * 6) & 63) as usize] as char } else { '=' });
        }
    }
    out
}

pub fn from_base64(text: &str) -> Option<Vec<u8>> {
    let mut out = Vec::with_capacity(text.len() / 4 * 3);
    let (mut value, mut bits) = (0u32, 0);
    for byte in text.bytes().filter(|byte| !byte.is_ascii_whitespace()) {
        let digit = match byte {
            b'A'..=b'Z' => byte - b'A', b'a'..=b'z' => byte - b'a' + 26, b'0'..=b'9' => byte - b'0' + 52,
            b'+' | b'-' => 62, b'/' | b'_' => 63, b'=' => break, _ => return None,
        };
        value = value << 6 | u32::from(digit);
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((value >> bits) as u8);
            value &= (1 << bits) - 1;
        }
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pictures_go_inside_the_page_or_beside_it() {
        let png = vec![0x89, b'P', b'N', b'G', 1, 2, 3];
        let picture = || Inline::Picture(FlowPicture { image: 0, width: 1000, height: 1000, ..FlowPicture::default() });
        let paragraph = FlowParagraph { inlines: vec![picture(), picture()], ..FlowParagraph::default() };
        let flow = Flow {
            sections: vec![FlowSection { blocks: vec![Block::Paragraph(paragraph)], ..FlowSection::default() }],
            images: vec![FlowImage { data: png.clone(), extension: "png".into() }],
            ..Flow::default()
        };
        assert_eq!(write(&flow).matches("src=\"data:image/png;base64,").count(), 2);
        let (page, files) = write_beside(&flow, "글 1_files");
        assert_eq!(files, vec![("image1.png".to_owned(), png)], "a picture shown twice is one file");
        assert_eq!(page.matches("src=\"%EA%B8%80%201_files/image1.png\"").count(), 2);
        assert!(!page.contains("base64,"));
    }
}
