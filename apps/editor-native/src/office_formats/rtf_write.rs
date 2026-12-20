//! A [`Flow`] written as rich text (RTF 1.9), which Word also opens under a .doc name.
use std::fmt::Write as _;

use super::flow::*;
use super::images;

struct Writer<'a> {
    flow: &'a Flow,
    fonts: Vec<String>,
    colors: Vec<u32>,
    in_note: bool,
    /// Memos begun and not ended: rich text writes what one says where it ends.
    memos: Vec<FlowMemo>,
    /// Word takes no memo in a header, footer or note.
    no_memos: bool,
    /// How many pictures off the line were written.
    shapes: u32,
}

fn twips(length: i32) -> i32 {
    (f64::from(length) / 5.0).round() as i32
}

pub fn write(flow: &Flow) -> Vec<u8> {
    let mut writer = Writer { flow, fonts: Vec::new(), colors: vec![0], in_note: false, memos: Vec::new(), no_memos: false, shapes: 0 };
    let base = flow.sections.iter().flat_map(|section| &section.blocks).find_map(|block| match block {
        Block::Paragraph(paragraph) if !paragraph.is_empty() => Some(paragraph.look.font.clone()),
        _ => None,
    }).unwrap_or_else(|| TextLook::default().font);
    writer.font(&base);
    let mut body = String::new();
    let facing = flow.sections.iter().any(|section| section.headers.iter().chain(&section.footers).any(|(kind, _)| *kind != PageKind::Both));
    for (index, section) in flow.sections.iter().enumerate() {
        let page = &section.page;
        if index > 0 {
            body.push_str("\\sect\n");
        }
        let _ = write!(body,
            "\\sectd\\sbkpage\\pgwsxn{}\\pghsxn{}\\marglsxn{}\\margrsxn{}\\margtsxn{}\\margbsxn{}\\headery{}\\footery{}",
            twips(page.width), twips(page.height), twips(page.left), twips(page.right), twips(page.top), twips(page.bottom), twips(page.header), twips(page.footer),
        );
        if page.landscape() {
            body.push_str("\\lndscpsxn");
        }
        if page.columns > 1 {
            let _ = write!(body, "\\cols{}\\colsx{}", page.columns, twips(page.column_gap));
        }
        if let Some(number) = section.first_page_number {
            let _ = write!(body, "\\pgnrestart\\pgnstarts{number}");
        }
        body.push('\n');
        for (tag, list) in [("header", &section.headers), ("footer", &section.footers)] {
            for (kind, blocks) in list {
                let ends: &[&str] = match kind {
                    PageKind::Both if facing => &["l", "r"],
                    PageKind::Both => &[""],
                    PageKind::Even => &["l"],
                    PageKind::Odd => &["r"],
                };
                for end in ends {
                    let _ = write!(body, "{{\\{tag}{end} ");
                    writer.no_memos = true;
                    writer.blocks(&mut body, blocks, 0, false);
                    writer.no_memos = false;
                    body.push_str("}\n");
                }
            }
        }
        writer.blocks(&mut body, &section.blocks, 0, true);
    }

    let mut out = String::from("{\\rtf1\\ansi\\ansicpg949\\uc1\\deff0\\deflang1033\\deflangfe1042{\\fonttbl");
    for (index, font) in writer.fonts.clone().iter().enumerate() {
        let _ = write!(out, "{{\\f{index}\\fnil\\fcharset129 ");
        characters(&mut out, font);
        out.push_str(";}");
    }
    out.push_str("}\n{\\colortbl;");
    for color in &writer.colors {
        let _ = write!(out, "\\red{}\\green{}\\blue{};", color >> 16 & 255, color >> 8 & 255, color & 255);
    }
    out.push_str("}\n");
    writer.list_tables(&mut out);
    out.push_str("{\\info{\\title ");
    characters(&mut out, &flow.title);
    out.push_str("}}\n\\viewkind1\\widowctrl\\ftnbj\\aenddoc\\aftnnar\\deftab800");
    if facing {
        out.push_str("\\facingp");
    }
    if let Some(page) = flow.sections.first().map(|section| &section.page) {
        let _ = write!(out, "\\paperw{}\\paperh{}\\margl{}\\margr{}\\margt{}\\margb{}", twips(page.width), twips(page.height), twips(page.left),
            twips(page.right), twips(page.top), twips(page.bottom));
        if page.landscape() {
            out.push_str("\\landscape");
        }
    }
    out.push('\n');
    out.push_str(&body);
    out.push('}');
    // Every character is ASCII by now.
    out.into_bytes()
}

/// `text` in ASCII, other letters as Unicode escapes.
fn characters(out: &mut String, text: &str) {
    for letter in text.chars() {
        match letter {
            '\\' | '{' | '}' => {
                out.push('\\');
                out.push(letter);
            }
            '\t' => out.push_str("\\tab "),
            '\n' => out.push_str("\\line "),
            '\u{A0}' => out.push_str("\\~"),
            '\u{AD}' => out.push_str("\\-"),
            ' '..='~' => out.push(letter),
            letter if letter < ' ' => {}
            letter => {
                let mut units = [0u16; 2];
                for unit in letter.encode_utf16(&mut units).iter() {
                    // A reader that knows no Unicode shows the question mark.
                    let _ = write!(out, "\\u{}?", *unit as i16);
                }
            }
        }
    }
}

fn line(edge: &Edge, color: usize) -> String {
    let kind = match edge.kind {
        EdgeKind::None => return "\\brdrnone".into(),
        EdgeKind::Solid => "\\brdrs",
        EdgeKind::Dash => "\\brdrdash",
        EdgeKind::Dot => "\\brdrdot",
        EdgeKind::Double => "\\brdrdb",
    };
    let width = (f64::from(edge.width) / 100.0 * 1440.0 / 25.4).round().clamp(5.0, 75.0) as i32;
    format!("{kind}\\brdrw{width}\\brdrcf{color}")
}

impl Writer<'_> {
    fn font(&mut self, name: &str) -> usize {
        self.fonts.iter().position(|known| known == name).unwrap_or_else(|| {
            self.fonts.push(name.to_owned());
            self.fonts.len() - 1
        })
    }

    fn color(&mut self, color: u32) -> usize {
        self.colors.iter().position(|known| *known == color).unwrap_or_else(|| {
            self.colors.push(color);
            self.colors.len() - 1
        }) + 1
    }

    fn list_tables(&self, out: &mut String) {
        if self.flow.lists.is_empty() {
            return;
        }
        out.push_str("{\\*\\listtable\n");
        for (index, list) in self.flow.lists.iter().enumerate() {
            let _ = write!(out, "{{\\list\\listtemplateid{}", index + 1);
            for place in 0..9usize {
                let Some(level) = list.levels.get(place).or(list.levels.last()) else { break };
                let mut text = String::new();
                let mut numbers = String::new();
                let mut count = 0;
                let kind = match level.bullet {
                    Some(mark) => {
                        count = 1;
                        characters(&mut text, &mark.to_string());
                        23
                    }
                    None => {
                        let mut letters = level.pattern.chars().peekable();
                        while let Some(letter) = letters.next() {
                            count += 1;
                            match letters.peek().and_then(|digit| digit.to_digit(10)).filter(|digit| letter == '^' && *digit > 0) {
                                Some(digit) => {
                                    letters.next();
                                    let _ = write!(text, "\\'{:02x}", digit - 1);
                                    let _ = write!(numbers, "\\'{count:02x}");
                                }
                                None => characters(&mut text, &letter.to_string()),
                            }
                        }
                        number_kind(&level.format)
                    }
                };
                let _ = write!(out,
                    "{{\\listlevel\\levelnfc{kind}\\levelnfcn{kind}\\leveljc0\\leveljcn0\\levelfollow1\\levelstartat{}{{\\leveltext\\'{count:02x}{text};}}{{\\levelnumbers{numbers};}}}}",
                    level.start.max(1),
                );
            }
            let _ = writeln!(out, "\\listid{}}}", index + 1);
        }
        out.push_str("}{\\*\\listoverridetable");
        for index in 1..=self.flow.lists.len() {
            let _ = write!(out, "{{\\listoverride\\listid{index}\\listoverridecount0\\ls{index}}}");
        }
        out.push_str("}\n");
    }

    /// `nest` is how many tables the blocks stand in; `closed` ends the last paragraph too.
    fn blocks(&mut self, out: &mut String, blocks: &[Block], nest: usize, closed: bool) {
        for (index, block) in blocks.iter().enumerate() {
            match block {
                Block::Paragraph(paragraph) => {
                    self.paragraph(out, paragraph, nest, "");
                    if closed || index + 1 < blocks.len() {
                        out.push_str("\\par\n");
                    }
                }
                Block::Table(table) => {
                    if table.caption_above {
                        self.blocks(out, &table.caption, nest, true);
                    }
                    self.table(out, table, nest + 1);
                    if !table.caption_above {
                        self.blocks(out, &table.caption, nest, true);
                    }
                }
            }
        }
    }

    fn paragraph(&mut self, out: &mut String, paragraph: &FlowParagraph, nest: usize, lead: &str) {
        let look = &paragraph.style;
        if paragraph.column_break {
            out.push_str("\\column ");
        }
        out.push_str("\\pard\\plain");
        if nest > 0 {
            let _ = write!(out, "\\intbl\\itap{nest}");
        }
        out.push_str(match look.align {
            Align::Justify => "\\qj",
            Align::Left => "\\ql",
            Align::Center => "\\qc",
            Align::Right => "\\qr",
            Align::Distribute => "\\qd",
        });
        let hang = (-look.indent).max(0);
        let _ = write!(out, "\\li{}\\ri{}\\fi{}\\sb{}\\sa{}", twips(look.left + hang), twips(look.right), twips(look.indent), twips(look.before).max(0), twips(look.after).max(0));
        let _ = match look.line {
            LineSpacing::Percent(percent) => write!(out, "\\sl{}\\slmult1", (f64::from(percent) / 120.0 * 240.0).round()),
            LineSpacing::Fixed(height) => write!(out, "\\sl-{}\\slmult0", twips(height)),
            LineSpacing::AtLeast(height) => write!(out, "\\sl{}\\slmult0", twips(height)),
            LineSpacing::Between(gap) => write!(out, "\\sl{}\\slmult0", twips(paragraph.size() + gap)),
        };
        for (on, word) in [
            (look.keep_with_next, "\\keepn"), (look.keep_lines, "\\keep"), (paragraph.page_break || look.page_break_before, "\\pagebb"), (look.widow_control, "\\widctlpar"),
        ] {
            if on {
                out.push_str(word);
            }
        }
        if let Some(level) = paragraph.outline {
            let _ = write!(out, "\\outlinelevel{}", level.min(8));
        }
        for (name, edge) in ["l", "r", "t", "b"].into_iter().zip(&look.borders) {
            if edge.shown() {
                let color = self.color(edge.color);
                let _ = write!(out, "\\brdr{name}{}\\brsp20", line(edge, color));
            }
        }
        if let Some(fill) = look.fill {
            let _ = write!(out, "\\cbpat{}", self.color(fill));
        }
        for stop in &look.tabs {
            out.push_str(match stop.kind {
                TabKind::Left => "",
                TabKind::Right => "\\tqr",
                TabKind::Center => "\\tqc",
                TabKind::Decimal => "\\tqdec",
            });
            let _ = write!(out, "{}\\tx{}", if stop.dotted { "\\tldot" } else { "" }, twips(stop.position));
        }
        if let Some(mark) = &paragraph.list {
            let _ = write!(out, "\\ls{}\\ilvl{}{{\\listtext ", mark.list + 1, mark.level.min(8));
            characters(out, &mark.marker);
            out.push_str(" }");
        }
        let _ = write!(out, "{} ", self.letters(&paragraph.look));
        out.push_str(lead);
        let mut links = 0;
        for inline in &paragraph.inlines {
            match inline {
                Inline::Text(text, look) => {
                    let _ = write!(out, "{{{} ", self.letters(look));
                    characters(out, text);
                    out.push('}');
                }
                Inline::Tab(_) => out.push_str("\\tab "),
                Inline::LineBreak(_) => out.push_str("\\line "),
                Inline::Picture(picture) => self.picture(out, picture),
                Inline::LinkStart(target) => {
                    let (word, address) = match target.strip_prefix('#') {
                        Some(name) => ("\\\\l ", name),
                        None => ("", target.as_str()),
                    };
                    let _ = write!(out, "{{\\field{{\\*\\fldinst HYPERLINK {word}\"");
                    characters(out, &address.replace('"', "%22"));
                    out.push_str("\"}{\\fldrslt ");
                    links += 1;
                }
                Inline::LinkEnd if links > 0 => {
                    links -= 1;
                    out.push_str("}}");
                }
                Inline::LinkEnd => {}
                Inline::Note { end, blocks, .. } if !self.in_note => {
                    self.in_note = true;
                    let _ = write!(out, "{{\\super\\chftn}}{{\\footnote{} ", if *end { "\\ftnalt" } else { "" });
                    let mut lead = "{\\super\\chftn}";
                    for (index, block) in blocks.iter().enumerate() {
                        match block {
                            Block::Paragraph(paragraph) => {
                                let paragraph = FlowParagraph { list: None, ..paragraph.clone() };
                                self.paragraph(out, &paragraph, 0, std::mem::take(&mut lead));
                                if index + 1 < blocks.len() {
                                    out.push_str("\\par ");
                                }
                            }
                            Block::Table(table) => self.table(out, table, 1),
                        }
                    }
                    out.push_str(lead);
                    out.push('}');
                    self.in_note = false;
                }
                Inline::Note { .. } => {}
                Inline::PageNumber(look) | Inline::PageCount(look) => {
                    let field = if matches!(inline, Inline::PageNumber(_)) { "PAGE" } else { "NUMPAGES" };
                    let letters = self.letters(look);
                    let _ = write!(out, "{{\\field{{\\*\\fldinst {field}}}{{\\fldrslt {{{letters} 1}}}}}}");
                }
                Inline::Bookmark(name) => {
                    out.push_str("{\\*\\bkmkstart ");
                    characters(out, name);
                    out.push_str("}{\\*\\bkmkend ");
                    characters(out, name);
                    out.push('}');
                }
                Inline::MemoStart(memo) => {
                    if !self.no_memos && !self.in_note {
                        let _ = write!(out, "{{\\*\\atrfstart {}}}", memo.id);
                        self.memos.push(memo.clone());
                    }
                }
                Inline::MemoEnd(id) => {
                    if let Some(at) = self.memos.iter().position(|memo| memo.id == *id) {
                        let memo = self.memos.remove(at);
                        self.memo(out, &memo);
                    }
                }
            }
        }
        for _ in 0..links {
            out.push_str("}}");
        }
    }

    fn memo(&mut self, out: &mut String, memo: &FlowMemo) {
        let initials: String = memo.author.chars().take(1).collect();
        let _ = write!(out, "{{\\*\\atrfend {}}}{{\\*\\atnid ", memo.id);
        characters(out, &initials);
        out.push_str("}{\\*\\atnauthor ");
        characters(out, &memo.author);
        let _ = write!(out, "}}\\chatn{{\\*\\annotation{{\\*\\atnref {}}}", memo.id);
        self.no_memos = true;
        self.blocks(out, &memo.blocks, 0, false);
        self.no_memos = false;
        out.push('}');
    }

    fn letters(&mut self, look: &TextLook) -> String {
        let (latin, hangul) = (self.font(&look.latin_font), self.font(&look.font));
        let mut out = format!("\\loch\\af{latin}\\hich\\af{latin}\\dbch\\af{hangul}\\f{hangul}\\fs{}", (f64::from(look.size) / 50.0).round());
        for (on, word) in [
            (look.bold, "\\b"), (look.italic, "\\i"), (look.strike, "\\strike"), (look.outline, "\\outl"), (look.shadow, "\\shad"), (look.emboss, "\\embo"),
            (look.engrave, "\\impr"), (look.superscript, "\\super"), (look.subscript, "\\sub"),
        ] {
            if on {
                out.push_str(word);
            }
        }
        out.push_str(match look.underline {
            Underline::None => "",
            Underline::Single => "\\ul",
            Underline::Double => "\\uldb",
            Underline::Dotted => "\\uld",
            Underline::Dashed => "\\uldash",
            Underline::Wave => "\\ulwave",
        });
        if let Some(color) = look.underline_color.filter(|_| look.underline != Underline::None) {
            let _ = write!(out, "\\ulc{}", self.color(color));
        }
        let _ = write!(out, "\\cf{}", self.color(look.color));
        if let Some(shade) = look.shade {
            let _ = write!(out, "\\chcbpat{}", self.color(shade));
        }
        if look.spacing != 0 {
            let _ = write!(out, "\\expndtw{}", twips(look.size * look.spacing / 100));
        }
        if look.ratio != 100 {
            let _ = write!(out, "\\charscalex{}", look.ratio);
        }
        if look.offset != 0 {
            let half = (look.size * look.offset / 100 / 50).abs();
            let _ = write!(out, "\\{}{half}", if look.offset > 0 { "dn" } else { "up" });
        }
        out
    }

    fn picture(&mut self, out: &mut String, picture: &FlowPicture) {
        let Some((mut data, mut extension)) = self.flow.images.get(picture.image).and_then(|image| images::for_web(image, picture.crop)) else { return };
        if extension == "gif" {
            let Some(png) = images::to_png(&data, "gif") else { return };
            (data, extension) = (png, "png".into());
        }
        let (width, height) = image_size(&data).unwrap_or((100, 100));
        let kind = if extension == "png" { "pngblip" } else { "jpegblip" };
        if let Some(place) = picture.place {
            let (across, down, from) = if place.from_paper { ("\\shpbxpage", "\\shpbypage", (1, 1)) } else { ("\\shpbxcolumn", "\\shpbypara", (2, 2)) };
            let wrap = match place.wrap {
                Wrap::Square => 2,
                Wrap::TopAndBottom => 1,
                Wrap::Behind | Wrap::InFront => 3,
            };
            let behind = u8::from(place.wrap == Wrap::Behind);
            self.shapes += 1;
            // The kind 75 is a picture's frame.
            let _ = write!(out,
                "{{\\shp{{\\*\\shpinst\\shpleft{}\\shptop{}\\shpright{}\\shpbottom{}\\shpfhdr0{across}\\shpbxignore{down}\\shpbyignore\\shpwr{wrap}\\shpwrk0\\shpfblwtxt{behind}\\shpz{}\\shplid{}{{\\sp{{\\sn shapeType}}{{\\sv 75}}}}{{\\sp{{\\sn posrelh}}{{\\sv {}}}}}{{\\sp{{\\sn posrelv}}{{\\sv {}}}}}{{\\sp{{\\sn fBehindDocument}}{{\\sv {behind}}}}}{{\\sp{{\\sn fLine}}{{\\sv 0}}}}{{\\sp{{\\sn pib}}{{\\sv ",
                twips(place.x), twips(place.y), twips(place.x + picture.width), twips(place.y + picture.height), self.shapes, 1024 + self.shapes, from.0, from.1,
            );
        }
        let _ = write!(out, "{{\\pict\\{kind}\\picw{width}\\pich{height}\\picwgoal{}\\pichgoal{}\n", twips(picture.width), twips(picture.height));
        out.reserve(data.len() * 2 + data.len() / 40);
        for part in data.chunks(64) {
            for byte in part {
                let _ = write!(out, "{byte:02x}");
            }
            out.push('\n');
        }
        out.push_str(if picture.place.is_some() { "}}}}}" } else { "}" });
    }

    fn row_setup(&mut self, table: &FlowTable, row: u16) -> String {
        let mut out = String::from("\\trowd");
        out.push_str(match table.align {
            Align::Center => "\\trqc",
            Align::Right => "\\trqr",
            _ => "\\trql",
        });
        out.push_str("\\trgaph0\\trleft0");
        if table.row_height(row) > 0 {
            let _ = write!(out, "\\trrh{}", twips(table.row_height(row)));
        }
        if table.repeat_header && (row == 0 || table.row_cells(row).first().is_some_and(|cell| cell.header)) {
            out.push_str("\\trhdr");
        }
        let mut edge = 0;
        for slot in table.row_slots(row) {
            let (cell, starts) = match slot {
                RowSlot::Starts(cell) => (cell, true),
                RowSlot::Continues(cell) => (cell, false),
                RowSlot::Empty(column) => {
                    edge += table.columns[usize::from(column)];
                    let _ = write!(out, "\\cellx{}", twips(edge));
                    continue;
                }
            };
            if cell.row_span > 1 {
                out.push_str(if starts { "\\clvmgf" } else { "\\clvmrg" });
            }
            out.push_str(match cell.vertical {
                CellAlign::Top => "\\clvertalt",
                CellAlign::Center => "\\clvertalc",
                CellAlign::Bottom => "\\clvertalb",
            });
            for (name, side) in ["l", "r", "t", "b"].into_iter().zip(&cell.borders) {
                let color = self.color(side.color);
                let _ = write!(out, "\\clbrdr{name}{}", line(side, color));
            }
            if let Some(fill) = cell.fill {
                let _ = write!(out, "\\clcbpat{}", self.color(fill));
            }
            // Word reads a cell's top and left margins the other way round.
            for (name, margin) in [("l", cell.margins[2]), ("t", cell.margins[0]), ("r", cell.margins[1]), ("b", cell.margins[3])] {
                let _ = write!(out, "\\clpad{name}{}\\clpadf{name}3", twips(margin).max(0));
            }
            edge += table.cell_width(cell);
            let _ = write!(out, "\\cellx{}", twips(edge));
        }
        out
    }

    fn table(&mut self, out: &mut String, table: &FlowTable, nest: usize) {
        for row in 0..table.rows {
            let setup = self.row_setup(table, row);
            if nest == 1 {
                out.push_str(&setup);
                out.push('\n');
            }
            for slot in table.row_slots(row) {
                if let RowSlot::Starts(cell) = slot {
                    self.blocks(out, &cell.blocks, nest, false);
                    if !matches!(cell.blocks.last(), Some(Block::Paragraph(_))) {
                        let _ = write!(out, "\\pard\\plain\\intbl\\itap{nest} ");
                    }
                } else {
                    let _ = write!(out, "\\pard\\plain\\intbl\\itap{nest} ");
                }
                out.push_str(if nest == 1 { "\\cell\n" } else { "\\nestcell{\\nonesttables\\par}\n" });
            }
            if nest == 1 {
                out.push_str("\\row\n");
            } else {
                let _ = writeln!(out, "{{\\*\\nesttableprops{setup}\\nestrow}}{{\\nonesttables\\par}}");
            }
        }
        if nest == 1 {
            out.push_str("\\pard\\plain ");
        }
    }
}

fn number_kind(format: &str) -> i32 {
    match format {
        "ROMAN_CAPITAL" => 1,
        "ROMAN_SMALL" => 2,
        "LATIN_CAPITAL" | "CIRCLED_LATIN_CAPITAL" => 3,
        "LATIN_SMALL" | "CIRCLED_LATIN_SMALL" => 4,
        "CIRCLED_DIGIT" => 18,
        "HANGUL_SYLLABLE" | "CIRCLED_HANGUL_SYLLABLE" => 24,
        "HANGUL_JAMO" | "CIRCLED_HANGUL_JAMO" => 25,
        "IDEOGRAPH" | "CIRCLED_IDEOGRAPH" => 10,
        _ => 0,
    }
}

pub fn format_of_kind(kind: i32) -> &'static str {
    match kind {
        1 => "ROMAN_CAPITAL",
        2 => "ROMAN_SMALL",
        3 => "LATIN_CAPITAL",
        4 => "LATIN_SMALL",
        18 => "CIRCLED_DIGIT",
        24 => "HANGUL_SYLLABLE",
        25 => "HANGUL_JAMO",
        10 | 39 => "IDEOGRAPH",
        _ => "DIGIT",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_picture_off_the_line_is_read_back_where_it_was() {
        let data = images::encode_png(2, 1, png::ColorType::Rgb, &[70, 130, 180, 0, 0, 0]).unwrap();
        let place = PicturePlace { x: 2000, y: 3000, from_paper: true, wrap: Wrap::Behind };
        let picture = FlowPicture { width: 6000, height: 3000, place: Some(place), ..FlowPicture::default() };
        let memo = FlowMemo { id: 1, author: "작성자".into(), blocks: vec![Block::Paragraph(FlowParagraph::default())], ..FlowMemo::default() };
        let paragraph = FlowParagraph {
            inlines: vec![Inline::MemoStart(memo), Inline::Text("글".into(), TextLook::default()), Inline::MemoEnd(1), Inline::Picture(picture)], ..FlowParagraph::default()
        };
        let flow = Flow {
            sections: vec![FlowSection { blocks: vec![Block::Paragraph(paragraph)], ..FlowSection::default() }],
            images: vec![FlowImage { data, extension: "png".into() }], ..Flow::default()
        };
        let bytes = write(&flow);
        let text = String::from_utf8(bytes.clone()).unwrap();
        assert_eq!(text.matches('{').count(), text.matches('}').count());
        assert!(text.contains("{\\*\\atrfstart 1}") && text.contains("{\\*\\annotation{\\*\\atnref 1}"));
        let read = super::super::rtf_read::read(&bytes).unwrap();
        let mut found = Vec::new();
        read.each_paragraph(&mut |paragraph| found.extend(paragraph.inlines.iter().filter_map(|inline| match inline {
            Inline::Picture(picture) => Some((picture.width, picture.height, picture.place)),
            _ => None,
        })));
        assert_eq!(found, [(6000, 3000, Some(place))]);
        assert!(!read.losses.contains(super::super::hwpx_read::LOST_SHAPES));
    }
}
