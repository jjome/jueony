//! A [`Flow`] written as a Hangul 3.0~97 document (.hwp, "V3.00"). Lengths are in hunit (1/1800
//! inch), letters in the combined (조합형) code and colours one of eight.
use std::collections::BTreeSet;

use super::codepage::encode_char;
use super::flow::*;
use super::hwpx_write::blocks_height;
use super::images;

pub const LOST_LETTERS: &str = "한글 97에 없는 글자(물음표로 바뀝니다)";
pub const LOST_LOOKS: &str = "8색이 아닌 글자색·배경색과 한글 97에 없는 글자 모양";
pub const LOST_LINKS: &str = "하이퍼링크와 책갈피(글자는 남습니다)";
pub const LOST_LISTS: &str = "자동 문단 번호와 글머리표(보이는 번호가 글자로 남습니다)";
pub const LOST_SECTIONS: &str = "둘째 구역부터의 용지 설정과 머리말·꼬리말";
pub const LOST_LINES: &str = "고정 값 줄 간격(비율로 바뀝니다)";
pub const LOST_WIDE: &str = "한글 97의 한계를 넘는 긴 문단이나 큰 개체";
pub const LOST_PAGE_COUNT: &str = "전체 쪽수 번호";

/// The record of one letter's look.
type Look = [u8; 31];

struct Writer<'a> {
    flow: &'a Flow,
    fonts: Vec<String>,
    /// The name each picture goes by, and its bytes.
    pictures: Vec<(usize, [i32; 4], String, Vec<u8>)>,
    losses: BTreeSet<&'static str>,
    notes: [u16; 2],
    page: PageSetup,
    /// 1 for the body's own paragraphs, more inside tables, notes and headers.
    depth: usize,
    /// Where the flags of the body's last paragraph are: they say whether the next starts a page.
    last_flags: Option<usize>,
    break_next: bool,
}

pub fn write(flow: &Flow) -> (Vec<u8>, BTreeSet<&'static str>) {
    let page = flow.sections.first().map(|section| section.page.clone()).unwrap_or_default();
    let mut writer = Writer {
        flow, fonts: Vec::new(), pictures: Vec::new(), losses: BTreeSet::new(), notes: [0; 2], page: page.clone(), depth: 0, last_flags: None, break_next: false,
    };
    let mut body = Vec::new();
    let mut lead = Vec::new();
    for (index, section) in flow.sections.iter().enumerate() {
        if index == 0 {
            writer.depth = 1;
            for (footer, list) in [(false, &section.headers), (true, &section.footers)] {
                for (kind, blocks) in list {
                    let mut control = object_start(16);
                    control.extend_from_slice(&[0; 8]);
                    control.push(u8::from(footer));
                    control.push(match kind {
                        PageKind::Both => 0,
                        PageKind::Even => 1,
                        PageKind::Odd => 2,
                    });
                    writer.list(&mut control, blocks, page.text_width(), &mut Vec::new());
                    lead.push(control);
                }
            }
            writer.depth = 0;
        } else {
            writer.losses.insert(LOST_SECTIONS);
            writer.break_next = true;
        }
        writer.inside(&mut body, &section.blocks, page.column_width(), &mut lead);
    }
    if flow.sections.is_empty() {
        writer.inside(&mut body, &[], page.column_width(), &mut lead);
    }
    end_of_list(&mut body);

    let mut out = b"HWP Document File V3.00 \x1a\x01\x02\x03\x04\x05".to_vec();
    out.extend_from_slice(&[0; 4]);
    // Paper of a size of its own.
    out.push(5);
    out.push(u8::from(page.landscape()));
    let (top, bottom) = (page.header.clamp(0, page.top.max(0)), page.footer.clamp(0, page.bottom.max(0)));
    for value in [page.width.max(page.height), page.width.min(page.height), top, bottom, page.left, page.right, page.top - top, page.bottom - bottom, 0] {
        out.extend_from_slice(&hunit(value).to_le_bytes());
    }
    // Protection, reserved bits, page and note numbers that follow a linked file, that file,
    // the description and the password mark.
    out.extend_from_slice(&[0; 4 + 2 + 2 + 40 + 24 + 2]);
    let first = flow.sections.first().and_then(|section| section.first_page_number).unwrap_or(1).clamp(1, 60_000) as u16;
    for value in [first, 1, 0, 213, 142, 71] {
        out.extend_from_slice(&value.to_le_bytes());
    }
    // ")" after a note's number, then its line's length; the page border; four flags, the
    // third for packing; the length of the information block.
    out.extend_from_slice(b")\x00");
    out.extend_from_slice(&[0; 10 + 4 + 2]);

    out.extend_from_slice(&string(&flow.title, 112));
    out.resize(out.len() + 112 * 8, 0);

    let plain = writer.letters(&TextLook::default());
    let shape = writer.shape(&FlowParagraph::default());
    for _ in 0..7 {
        out.extend_from_slice(&(writer.fonts.len() as u16).to_le_bytes());
        for font in &writer.fonts {
            out.extend_from_slice(&string(font, 40));
        }
    }
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&string("바탕글", 20));
    out.extend_from_slice(&plain);
    out.extend_from_slice(&shape);
    out.append(&mut body);
    for (_, _, name, data) in &writer.pictures {
        out.extend_from_slice(&1u32.to_le_bytes());
        out.extend_from_slice(&((data.len() + 32) as u32).to_le_bytes());
        out.extend_from_slice(&string(name, 16));
        out.extend_from_slice(&string(name.rsplit('.').next().unwrap_or("jpg"), 16));
        out.extend_from_slice(data);
    }
    out.extend_from_slice(&[0; 8]);
    (out, writer.losses)
}

/// A length in HWPUNIT as hunit.
fn hunit(value: i32) -> u16 {
    (value / 4).clamp(0, 65_535) as u16
}

/// `text` in the combined code, one byte for a Latin letter, filled up to `size` with zeros.
fn string(text: &str, size: usize) -> Vec<u8> {
    let mut bytes = Vec::new();
    for letter in text.chars() {
        let encoded = if letter.is_ascii() { vec![letter as u8] } else { encode_char(1361, letter).unwrap_or_else(|| vec![b'?']) };
        if bytes.len() + encoded.len() >= size {
            break;
        }
        bytes.extend_from_slice(&encoded);
    }
    bytes.resize(size, 0);
    bytes
}

/// Code, a double word, and the code again: every object starts so and counts as four letters.
fn object_start(code: u16) -> Vec<u8> {
    let mut bytes = code.to_le_bytes().to_vec();
    bytes.extend_from_slice(&0u32.to_le_bytes());
    bytes.extend_from_slice(&code.to_le_bytes());
    bytes
}

fn end_of_list(out: &mut Vec<u8>) {
    out.resize(out.len() + 43, 0);
}

/// An automatic number: the code, its kind, the number and the code again.
fn number_code(kind: u16, number: u16) -> Vec<u8> {
    [18, kind, number, 18].into_iter().flat_map(u16::to_le_bytes).collect()
}

const COLORS: [u32; 8] = [0x00_0000, 0x00_00FF, 0x00_FF00, 0x00_FFFF, 0xFF_0000, 0xFF_00FF, 0xFF_FF00, 0xFF_FFFF];

/// How far two colours are from each other.
fn distance(one: u32, other: u32) -> i32 {
    [16, 8, 0].iter().map(|shift| {
        let gap = (one >> shift & 255) as i32 - (other >> shift & 255) as i32;
        gap * gap
    }).sum()
}

/// One of the eight colours, the nearest to `color`, and whether it is the very one.
fn palette(color: u32) -> (u8, bool) {
    let index = (0..8).min_by_key(|index| distance(COLORS[*index], color)).unwrap_or(0);
    (index as u8, COLORS[index] == color)
}

/// A background as a palette colour and how much of it is laid on white.
fn shade(color: u32) -> (u8, u8) {
    let mut best = (0, 0, i32::MAX);
    for (index, base) in COLORS.iter().enumerate().take(7) {
        for percent in (5..=100u32).step_by(5) {
            let mixed = [16, 8, 0].iter().fold(0, |mixed, shift| {
                mixed | ((base >> shift & 255) * percent + 255 * (100 - percent)) / 100 << shift
            });
            let gap = distance(mixed, color);
            if gap < best.2 {
                best = (index as u8, percent as u8, gap);
            }
        }
    }
    (best.0, best.1)
}

/// `letter` in Hangul 3.0's two-byte code.
fn letter_code(letter: char) -> Option<u16> {
    let code = letter as u32;
    match letter {
        ' '..='~' | '\u{A0}'..='\u{FF}' => return Some(code as u16),
        '“' => return Some(0x0081),
        '”' => return Some(0x0082),
        '‘' => return Some(0x0083),
        '’' => return Some(0x0084),
        '\u{2002}' | '\u{2003}' | '\u{2007}' => return Some(0x20),
        '‐' | '–' | '℃' | 'ℓ' | '←' | '↓' | '∙' | '⋅' | '※' => return Some(code as u16),
        '▪' => return Some(0x2F08),
        '◦' => return Some(0x2F14),
        '▸' => return Some(0x2F67),
        'Ⅰ'..='Ⅹ' => return Some((0x3590 + code - 0x2160) as u16),
        '①'..='⑩' => return Some((0x36E7 + code - 0x2460) as u16),
        _ => {}
    }
    if ('가'..='힣').contains(&letter) || ('ㄱ'..='ㆎ').contains(&letter) {
        return encode_char(1361, letter).filter(|bytes| bytes.len() == 2).map(|bytes| u16::from_be_bytes([bytes[0], bytes[1]]));
    }
    let bytes = encode_char(949, letter).filter(|bytes| bytes.len() == 2 && bytes[1] >= 0xA1)?;
    let (row, cell) = (u16::from(bytes[0]), u16::from(bytes[1]) - 0xA1);
    match row {
        0xA1..=0xAC => Some(0x3401 + (row - 0xA1) * 96 + cell),
        0xCA..=0xFD => Some(0x4000 + (row - 0xCA) * 94 + cell),
        _ => None,
    }
}

/// One unit of a paragraph, as its length counts them: a letter, or a quarter of a control.
#[derive(Clone, Copy)]
struct Unit {
    /// Where it starts in the line's bytes.
    at: usize,
    look: Look,
    /// How wide it is, for where the lines break.
    width: i32,
}

/// A paragraph's letters and controls as they are gathered.
#[derive(Default)]
struct Line {
    bytes: Vec<u8>,
    units: Vec<Unit>,
}

impl Line {
    fn letter(&mut self, code: u16, look: Look, width: i32) {
        self.units.push(Unit { at: self.bytes.len(), look, width });
        self.bytes.extend_from_slice(&code.to_le_bytes());
    }

    fn control(&mut self, bytes: &[u8], look: Look, width: i32) {
        let at = self.bytes.len();
        self.units.extend((0..4).map(|index| Unit { at, look, width: if index == 0 { width } else { 0 } }));
        self.bytes.extend_from_slice(bytes);
    }
}

impl Writer<'_> {
    fn font(&mut self, name: &str) -> u8 {
        let index = self.fonts.iter().position(|known| known == name).unwrap_or_else(|| {
            if self.fonts.len() >= 200 {
                return 0;
            }
            self.fonts.push(name.to_owned());
            self.fonts.len() - 1
        });
        index as u8
    }

    fn letters(&mut self, look: &TextLook) -> Look {
        let mut out = [0u8; 31];
        let (hangul, latin) = (self.font(&look.font), self.font(&look.latin_font));
        out[..2].copy_from_slice(&((look.size / 4).clamp(25, 5000) as u16).to_le_bytes());
        out[2..9].copy_from_slice(&[hangul, latin, hangul, hangul, latin, hangul, hangul]);
        out[9..16].fill(look.ratio.clamp(50, 200) as u8);
        out[16..23].fill(look.spacing.clamp(-50, 50) as i8 as u8);
        let (color, exact) = palette(look.color);
        let (back, percent) = look.shade.map_or((0, 0), shade);
        (out[23], out[24], out[25]) = (back, color, percent);
        for (bit, on) in [look.italic, look.bold, look.underline != Underline::None, look.outline, look.shadow, look.superscript, look.subscript].into_iter().enumerate() {
            out[26] |= u8::from(on) << bit;
        }
        if !exact || look.strike || look.emboss || look.engrave || look.offset != 0 || !matches!(look.underline, Underline::None | Underline::Single) {
            self.losses.insert(LOST_LOOKS);
        }
        out
    }

    fn shape(&mut self, paragraph: &FlowParagraph) -> Vec<u8> {
        let look = &paragraph.style;
        let mut out = Vec::with_capacity(187);
        // The left margin is the lines' after a hanging first one.
        out.extend_from_slice(&hunit(look.left + (-look.indent).max(0)).to_le_bytes());
        out.extend_from_slice(&hunit(look.right).to_le_bytes());
        out.extend_from_slice(&((look.indent / 4).clamp(-32_000, 32_000) as i16).to_le_bytes());
        let size = paragraph.size().max(100);
        if !matches!(look.line, LineSpacing::Percent(_)) {
            self.losses.insert(LOST_LINES);
        }
        let percent = match look.line {
            LineSpacing::Percent(percent) => percent,
            LineSpacing::Fixed(height) | LineSpacing::AtLeast(height) => height * 100 / size,
            LineSpacing::Between(gap) => (size + gap) * 100 / size,
        };
        out.extend_from_slice(&(percent.clamp(50, 500) as u16).to_le_bytes());
        out.extend_from_slice(&hunit(look.after).to_le_bytes());
        out.push(0);
        out.push(match look.align {
            Align::Justify => 0,
            Align::Left => 1,
            Align::Right => 2,
            Align::Center => 3,
            Align::Distribute => 4,
        });
        for index in 0..40u16 {
            // Where the paragraph has no stop of its own the usual ones stand, 1000 hunit apart.
            let (kind, dotted, position) = match look.tabs.get(usize::from(index)) {
                Some(stop) => (match stop.kind {
                    TabKind::Left => 0,
                    TabKind::Right => 1,
                    TabKind::Center => 2,
                    TabKind::Decimal => 3,
                }, stop.dotted, hunit(stop.position)),
                None => (0, false, 1000 * (index + 1)),
            };
            out.extend_from_slice(&[kind, u8::from(dotted)]);
            out.extend_from_slice(&position.to_le_bytes());
        }
        let columns = if self.depth <= 1 { self.page.columns.clamp(1, 20) as u8 } else { 1 };
        out.extend_from_slice(&[columns, 0]);
        out.extend_from_slice(&hunit(if columns > 1 { self.page.column_gap } else { 0 }).to_le_bytes());
        out.extend_from_slice(&[0; 4]);
        out.push(look.fill.map_or(0, |fill| shade(fill).1));
        out.push(u8::from(look.borders.iter().any(Edge::shown)));
        out.push(0);
        out.extend_from_slice(&hunit(look.before).to_le_bytes());
        out.extend_from_slice(&[0; 2]);
        out
    }

    /// A whole list of paragraphs, its end included.
    fn list(&mut self, out: &mut Vec<u8>, blocks: &[Block], width: i32, lead: &mut Vec<Vec<u8>>) {
        self.inside(out, blocks, width, lead);
        end_of_list(out);
    }

    /// `lead` holds the controls the first paragraph starts with.
    fn inside(&mut self, out: &mut Vec<u8>, blocks: &[Block], width: i32, lead: &mut Vec<Vec<u8>>) {
        self.depth += 1;
        for (index, block) in blocks.iter().enumerate() {
            match block {
                // A line that only starts a page for the table after it: the table starts it here.
                Block::Paragraph(paragraph) if self.depth == 1 && paragraph.page_break && paragraph.is_empty() && matches!(blocks.get(index + 1), Some(Block::Table(_))) =>
                    self.break_next = true,
                Block::Paragraph(paragraph) => self.paragraph(out, paragraph, width, lead),
                Block::Table(table) => {
                    let mut line = Line::default();
                    let look = self.letters(&TextLook::default());
                    for control in lead.drain(..) {
                        line.control(&control, look, 0);
                    }
                    let height = self.table(&mut line, table, look);
                    let align = if table.align == Align::Justify { Align::Left } else { table.align };
                    let holder = FlowParagraph { style: ParagraphLook { align, ..ParagraphLook::default() }, ..FlowParagraph::default() };
                    self.record(out, &holder, &line, width, height);
                }
            }
        }
        if blocks.is_empty() {
            self.paragraph(out, &FlowParagraph::default(), width, lead);
        }
        self.depth -= 1;
    }

    fn paragraph(&mut self, out: &mut Vec<u8>, paragraph: &FlowParagraph, width: i32, lead: &mut Vec<Vec<u8>>) {
        let mut line = Line::default();
        let base = self.letters(&paragraph.look);
        for control in lead.drain(..) {
            line.control(&control, base, 0);
        }
        if let Some(mark) = &paragraph.list {
            self.losses.insert(LOST_LISTS);
            self.text(&mut line, &format!("{} ", mark.marker), &paragraph.look);
        }
        // Hangul 97 has no line end within a paragraph, so each line becomes a paragraph.
        let mut shown = paragraph.clone();
        let mut tall = 0;
        for inline in &paragraph.inlines {
            match inline {
                Inline::Text(text, look) => {
                    for (index, part) in text.split('\n').enumerate() {
                        if index > 0 {
                            self.end_line(out, &mut shown, &mut line, width, &mut tall);
                        }
                        self.text(&mut line, part, look);
                    }
                }
                Inline::Tab(look) => self.text(&mut line, "\t", look),
                Inline::LineBreak(_) => self.end_line(out, &mut shown, &mut line, width, &mut tall),
                Inline::Picture(picture) => {
                    self.picture(&mut line, picture, base);
                    if picture.place.is_none() {
                        tall = tall.max(picture.height);
                    }
                }
                Inline::LinkStart(_) | Inline::Bookmark(_) => {
                    self.losses.insert(LOST_LINKS);
                }
                Inline::LinkEnd | Inline::MemoStart(_) | Inline::MemoEnd(_) => {}
                Inline::Note { end, blocks, look } => {
                    let look = self.letters(look);
                    self.notes[usize::from(*end)] += 1;
                    let number = self.notes[usize::from(*end)];
                    let room = self.page.text_width();
                    let mut control = object_start(17);
                    control.extend_from_slice(&[0; 8]);
                    for value in [number, u16::from(*end), hunit(room)] {
                        control.extend_from_slice(&value.to_le_bytes());
                    }
                    let mut first = vec![number_code(if *end { 2 } else { 1 }, number)];
                    self.list(&mut control, blocks, room, &mut first);
                    line.control(&control, look, 500);
                }
                Inline::PageNumber(look) => {
                    let look = self.letters(look);
                    line.control(&number_code(0, 1), look, 500);
                }
                Inline::PageCount(_) => {
                    self.losses.insert(LOST_PAGE_COUNT);
                }
            }
        }
        self.record(out, &shown, &line, width, tall);
    }

    /// Writes the line gathered so far as a paragraph and makes `shown` the look of the next.
    fn end_line(&mut self, out: &mut Vec<u8>, shown: &mut FlowParagraph, line: &mut Line, width: i32, tall: &mut i32) {
        let after = std::mem::take(&mut shown.style.after);
        self.record(out, shown, line, width, std::mem::take(tall));
        *line = Line::default();
        (shown.page_break, shown.column_break, shown.style.page_break_before, shown.style.before) = (false, false, false, 0);
        shown.style.left += (-shown.style.indent).max(0);
        shown.style.indent = 0;
        shown.style.after = after;
    }

    fn text(&mut self, line: &mut Line, text: &str, look: &TextLook) {
        let record = self.letters(look);
        for letter in text.chars() {
            match letter {
                '\t' => {
                    let bytes: Vec<u8> = [9u16, 0, 0, 9].into_iter().flat_map(u16::to_le_bytes).collect();
                    line.control(&bytes, record, look.size * 2);
                }
                '\u{AD}' => {}
                letter => {
                    let code = letter_code(letter).unwrap_or_else(|| {
                        self.losses.insert(LOST_LETTERS);
                        u16::from(b'?')
                    });
                    let wide = if letter.is_ascii() { look.size / 2 } else { look.size };
                    line.letter(code, record, wide * look.ratio / 100);
                }
            }
        }
    }

    fn record(&mut self, out: &mut Vec<u8>, paragraph: &FlowParagraph, line: &Line, width: i32, tall: i32) {
        // A paragraph counts its letters in two bytes, its own end among them.
        let mut count = line.units.len();
        if count > 60_000 {
            self.losses.insert(LOST_WIDE);
            count = 60_000;
            // Never in the middle of a control.
            while count > 0 && line.units[count - 1].at == line.units[count].at {
                count -= 1;
            }
        }
        let units = &line.units[..count];
        let bytes = line.units.get(count).map_or(line.bytes.len(), |unit| unit.at);
        let base = match units.first() {
            Some(unit) => unit.look,
            None => self.letters(&paragraph.look),
        };
        let room = (width - paragraph.style.left - paragraph.style.right).max(1000);
        let mut starts = vec![0usize];
        let mut used = 0;
        for (index, unit) in units.iter().enumerate() {
            if used > 0 && used + unit.width > room {
                starts.push(index);
                used = 0;
            }
            used += unit.width;
        }
        if self.depth == 1 {
            let starts_page = std::mem::take(&mut self.break_next) || paragraph.page_break || paragraph.style.page_break_before;
            if let Some(at) = self.last_flags.filter(|_| starts_page) {
                out[at] |= 2;
            }
            self.last_flags = Some(out.len() + 6);
        }
        out.push(0);
        out.extend_from_slice(&(count as u16 + 1).to_le_bytes());
        out.extend_from_slice(&(starts.len() as u16).to_le_bytes());
        let mixed = units.iter().any(|unit| unit.look != base);
        out.push(u8::from(mixed));
        // Flags, the special letters used and the style.
        out.extend_from_slice(&[0; 1 + 4 + 1]);
        out.extend_from_slice(&base);
        let shape = self.shape(paragraph);
        out.extend_from_slice(&shape);
        let height = hunit(paragraph.size().max(tall));
        for start in starts {
            for value in [start as u16, 0, height, 0, 0, 0, 0] {
                out.extend_from_slice(&value.to_le_bytes());
            }
        }
        if mixed {
            let mut last = base;
            for look in units.iter().map(|unit| unit.look).chain([base]) {
                if look == last {
                    out.push(1);
                } else {
                    out.push(0);
                    out.extend_from_slice(&look);
                    last = look;
                }
            }
        }
        out.extend_from_slice(&line.bytes[..bytes]);
        out.extend_from_slice(&13u16.to_le_bytes());
    }

    /// What tables and pictures have in common: where it stands, its margins and its size.
    fn frame(&mut self, place: Option<PicturePlace>, tall: Option<Align>, size: (i32, i32)) -> Vec<u8> {
        if size.0 > 260_000 || size.1 > 260_000 {
            self.losses.insert(LOST_WIDE);
        }
        let mut out = vec![0u8; 84];
        let (mut x, mut y) = (0, 0);
        if let Some(place) = place {
            (x, y) = (hunit(place.x), hunit(place.y));
            out[8] = if place.from_paper { 3 } else { 1 };
            out[9] = match place.wrap {
                Wrap::TopAndBottom => 0,
                Wrap::Square => 2,
                Wrap::Behind | Wrap::InFront => 1,
            };
        } else if let Some(align) = tall {
            // Not in its line: minus one to three mean left, right and centre.
            out[8] = 1;
            x = match align {
                Align::Right => -2i16,
                Align::Center => -3,
                _ => -1,
            } as u16;
        }
        for (at, value) in [(10, x), (12, y), (42, hunit(size.0)), (44, hunit(size.1))] {
            out[at..at + 2].copy_from_slice(&value.to_le_bytes());
        }
        out
    }

    /// Adds the table and tells how tall it makes its line.
    fn table(&mut self, line: &mut Line, table: &FlowTable, look: Look) -> i32 {
        let mut table = table.clone();
        if table.columns.is_empty() {
            table.columns.push(self.page.column_width());
        }
        // Edges nearer than 40 HWPUNIT would be read as one.
        table.columns.iter_mut().for_each(|width| *width = (*width).max(200));
        table.rows = table.rows.max(1);
        table.fill_gaps();
        if table.cells.len() > 5000 {
            self.losses.insert(LOST_WIDE);
            table.cells.truncate(5000);
        }
        let heights: Vec<i32> = (0..table.rows).map(|row| {
            let text = table.cells.iter().filter(|cell| cell.row == row && cell.row_span <= 1)
                .map(|cell| blocks_height(&cell.blocks, (table.cell_width(cell) - 280).max(500)) + 280).max();
            table.row_height(row).max(text.unwrap_or(0)).max(400)
        }).collect();
        let height: i32 = heights.iter().sum();
        let in_line = self.depth > 1 || height < (self.page.height - self.page.top - self.page.bottom) / 3;
        let mut control = object_start(10);
        let mut frame = self.frame(None, (!in_line).then_some(table.align), (table.width(), height));
        // Inside margins of 35 hunit: about half a millimetre.
        for at in (26..42).step_by(2) {
            frame[at] = 35;
        }
        frame[70..72].copy_from_slice(&u16::from(table.caption_above).to_le_bytes());
        frame[80..82].copy_from_slice(&(table.cells.len() as u16).to_le_bytes());
        control.extend_from_slice(&frame);
        let line_kind = |edge: &Edge| match edge.kind {
            EdgeKind::None => 0u8,
            EdgeKind::Solid if edge.width >= 35 => 2,
            EdgeKind::Solid => 1,
            EdgeKind::Dash | EdgeKind::Dot => 3,
            EdgeKind::Double => 4,
        };
        for cell in &table.cells {
            let x: i32 = table.columns[..usize::from(cell.column).min(table.columns.len())].iter().sum();
            let top = usize::from(cell.row).min(heights.len());
            let end = (top + usize::from(cell.row_span.max(1))).min(heights.len());
            let (y, tall): (i32, i32) = (heights[..top].iter().sum(), heights[top..end].iter().sum());
            let (color, percent) = cell.fill.map_or((0, 0), shade);
            let mut record = [0u8; 27];
            (record[0], record[1]) = (cell.row.min(255) as u8, cell.column.min(255) as u8);
            record[2..4].copy_from_slice(&u16::from(color).to_le_bytes());
            let width = table.cell_width(cell);
            for (at, value) in [(4, x), (6, y), (8, width), (10, tall), (12, blocks_height(&cell.blocks, (width - 280).max(500)))] {
                record[at..at + 2].copy_from_slice(&hunit(value).to_le_bytes());
            }
            record[19] = match cell.vertical {
                CellAlign::Top => 0,
                CellAlign::Center => 1,
                CellAlign::Bottom => 2,
            };
            for (index, edge) in cell.borders.iter().enumerate() {
                record[20 + index] = line_kind(edge);
            }
            record[24] = percent;
            control.extend_from_slice(&record);
        }
        for cell in &table.cells {
            self.list(&mut control, &cell.blocks, (table.cell_width(cell) - 280).max(500), &mut Vec::new());
        }
        // Without a caption its list is empty.
        if !table.caption.is_empty() {
            self.inside(&mut control, &table.caption, table.width(), &mut Vec::new());
        }
        end_of_list(&mut control);
        line.control(&control, look, if in_line { table.width() } else { 0 });
        if in_line { height } else { 0 }
    }

    fn picture(&mut self, line: &mut Line, picture: &FlowPicture, look: Look) {
        let known = self.pictures.iter().find(|(image, crop, ..)| *image == picture.image && *crop == picture.crop).map(|(_, _, name, _)| name.clone());
        let name = match known {
            Some(name) => name,
            None => {
                let Some((data, extension)) = self.flow.images.get(picture.image).and_then(|image| images::for_web(image, picture.crop)) else { return };
                let name = format!("E$${:05}.{}", self.pictures.len(), if extension == "jpeg" { "jpg" } else { extension.as_str() });
                self.pictures.push((picture.image, picture.crop, name.clone(), data));
                name
            }
        };
        let mut control = object_start(11);
        let mut frame = self.frame(picture.place, None, (picture.width, picture.height));
        frame.resize(348, 0);
        // Hangul 2024 sets this option on every picture it writes, and shows one without it as a negative.
        frame[14..16].copy_from_slice(&0x0002u16.to_le_bytes());
        // 2: the picture is in the document.
        frame[74] = 2;
        frame[83..83 + 256].copy_from_slice(&string(&name, 256));
        control.extend_from_slice(&frame);
        end_of_list(&mut control);
        line.control(&control, look, if picture.place.is_some() { 0 } else { picture.width });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_picture_is_not_shown_as_a_negative() {
        let data = images::encode_png(1, 1, png::ColorType::Rgb, &[70, 130, 180]).unwrap();
        let picture = FlowPicture {
            image: 0, width: 3000, height: 3000, description: String::new(), link: None, place: None, crop: [0; 4],
        };
        let paragraph = FlowParagraph { inlines: vec![Inline::Picture(picture)], ..Default::default() };
        let flow = Flow {
            sections: vec![FlowSection { blocks: vec![Block::Paragraph(paragraph)], ..Default::default() }],
            images: vec![FlowImage { data, extension: "png".into() }], ..Default::default()
        };
        let (bytes, _) = write(&flow);
        // The frame's name is 83 bytes in, its options 14.
        let name = bytes.windows(12).position(|part| part == b"E$$00000.png").unwrap();
        assert_eq!(bytes[name - 83 + 14..name - 83 + 16], 0x0002u16.to_le_bytes());
    }
}
