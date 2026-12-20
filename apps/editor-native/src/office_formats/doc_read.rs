//! A Word 97-2003 document (the binary .doc, MS-DOC) read into a [`Flow`].
//!
//! The text lies in pieces of the WordDocument stream. How letters and paragraphs look is told by
//! lists of property changes kept for stretches of that stream, over what the styles say; a table
//! is a run of paragraphs whose cells and rows end with marks of their own.
use std::collections::HashMap;
use std::ops::Range;

use super::doc_parts::{Anchor, Blip, ListLooks, Parts, Piece, Stretch, Style, blip, each_change, long, records, short, signed};
use super::docx_read::{Field, field_kind, hanging};
use super::flow::*;
use super::hwpx_read::{LOST_SHAPES, push_text, readable_bullet};
use super::rtf_read::{CellSetup, Row, table, with_file_header};

const NOT_WORD: &str = "Word 97-2003 문서가 아닙니다.";
const LOCKED: &str = "암호가 걸린 Word 97-2003 문서는 열 수 없습니다. Word에서 암호를 풀고 저장한 뒤 여세요.";
const OLDER: &str = "Word 95 이전의 문서는 열 수 없습니다. Word에서 *.docx로 저장한 뒤 여세요.";
const DAMAGED: &str = "Word 문서가 손상되어 읽을 수 없습니다.";
const LOST_BOX_TEXT: &str = "글상자와 그 안의 글";

/// Twentieths of a point as HWPUNIT.
fn twips(value: i32) -> i32 {
    value.saturating_mul(5)
}

// ---- colours and lines ----

/// Word 97's sixteen colours.
fn palette(index: u8) -> u32 {
    const COLORS: [u32; 17] = [
        0, 0, 0x0000FF, 0x00FFFF, 0x00FF00, 0xFF00FF, 0xFF0000, 0xFFFF00, 0xFFFFFF, 0x000080, 0x008080, 0x008000, 0x800080, 0x800000, 0x808000, 0x808080, 0xC0C0C0,
    ];
    COLORS.get(usize::from(index)).copied().unwrap_or(0)
}

/// A colour of four bytes; none for "automatic".
fn color(value: &[u8]) -> Option<u32> {
    match value {
        [red, green, blue, 0] => Some(u32::from(*red) << 16 | u32::from(*green) << 8 | u32::from(*blue)),
        _ => None,
    }
}

/// The fill of a shading: ten bytes, or two in older files.
fn shading(value: &[u8]) -> Option<u32> {
    if value.len() >= 10 {
        return if short(value, 8)? == 1 { color(&value[..4]) } else { color(&value[4..8]) };
    }
    let packed = short(value, 0)?;
    if packed == 0xFFFF {
        return None;
    }
    let (fore, back, pattern) = ((packed & 31) as u8, (packed >> 5 & 31) as u8, packed >> 10);
    let chosen = if pattern == 1 { fore } else { back };
    (chosen != 0).then(|| palette(chosen))
}

/// A border line: eight bytes, or four in older files.
fn border(value: &[u8]) -> Edge {
    let (width, kind, color) = match value {
        [red, green, blue, auto, width, kind, _, _] => (*width, *kind, color(&[*red, *green, *blue, *auto]).unwrap_or(0)),
        [255, 255, 255, 255] => return Edge::default(),
        [width, kind, color, _] => (*width, *kind, palette(*color)),
        _ => return Edge::default(),
    };
    let kind = match kind {
        0 | 255 => return Edge::default(),
        3 | 10..=19 | 21 => EdgeKind::Double,
        6 => EdgeKind::Dot,
        7..=9 | 22 | 23 => EdgeKind::Dash,
        _ => EdgeKind::Solid,
    };
    // Eighths of a point in hundredths of a millimetre.
    Edge { kind, width: (f64::from(width) / 8.0 / 72.0 * 2540.0).round().clamp(10.0, 500.0) as i32, color }
}

// ---- what is gathered for letters and paragraphs ----

#[derive(Clone, Default)]
struct Letters {
    look: TextLook,
    hidden: bool,
    deleted: bool,
    /// Where in the Data stream the picture this letter stands for is.
    picture: Option<u32>,
    /// A letter of a symbol font: the font and the letter.
    symbol: Option<(u16, u16)>,
}

#[derive(Clone, Default)]
struct Setup {
    look: ParagraphLook,
    outline: Option<u8>,
    /// The list, from 1, and the level; 0 for none.
    list: (u16, u8),
    in_table: bool,
    row_end: bool,
    depth: usize,
    inner_cell_end: bool,
    inner_row_end: bool,
}

#[derive(Clone, Default)]
struct RowSetup {
    row: Row,
    /// Left, right, top, bottom, then the lines between cells: up and down, and across.
    lines: [Edge; 6],
    gap: Option<i32>,
}

/// One depth of tables: the cell being filled, the cells of the row, the rows.
#[derive(Default)]
struct Level {
    blocks: Vec<Block>,
    cells: Vec<Vec<Block>>,
    rows: Vec<(RowSetup, Vec<Vec<Block>>)>,
}

struct Reader {
    main: Vec<u8>,
    data: Vec<u8>,
    text: Vec<u16>,
    pieces: Vec<Piece>,
    letters: Vec<Stretch>,
    paragraphs: Vec<Stretch>,
    styles: Vec<Style>,
    fonts: Vec<String>,
    base: TextLook,
    lists: Vec<Option<ListLooks>>,
    counter: ListCounter,
    /// Where each note's mark is → whether it is an endnote, and its text.
    notes: HashMap<usize, (bool, Range<usize>)>,
    comments: HashMap<usize, (String, Range<usize>)>,
    memos: u32,
    anchors: Vec<Anchor>,
    /// Drawing object → its picture's number, and the pictures.
    shapes: HashMap<u32, usize>,
    store: Vec<Option<Blip>>,
    /// The open fields: the instruction so far, whether its result has begun, whether it is a link.
    fields: Vec<(String, bool, bool)>,
    page: PageSetup,
    flow: Flow,
    depth: usize,
}

/// Reads the document in `bytes`, or tells why it cannot be.
pub fn read(bytes: &[u8]) -> Result<Flow, &'static str> {
    let streams = crate::adapters::engine_calls::compound_streams(bytes, &["WordDocument", "1Table", "0Table", "Data"]).ok_or(NOT_WORD)?;
    let mut streams = streams.into_iter();
    let mut next = || streams.next().flatten();
    let (main, one, zero, data) = (next(), next(), next(), next());
    read_streams(main.ok_or(NOT_WORD)?, one, zero, data.unwrap_or_default())
}

fn read_streams(main: Vec<u8>, one: Option<Vec<u8>>, zero: Option<Vec<u8>>, data: Vec<u8>) -> Result<Flow, &'static str> {
    match short(&main, 0) {
        Some(0xA5EC) => {}
        Some(0xA5DC | 0xA5DB | 0xA59B) => return Err(OLDER),
        _ => return Err(NOT_WORD),
    }
    let (version, flags) = (short(&main, 2).ok_or(DAMAGED)?, short(&main, 10).ok_or(DAMAGED)?);
    if version < 0x00C0 {
        return Err(OLDER);
    }
    if flags & 0x0100 != 0 {
        return Err(LOCKED);
    }
    let table = if flags & 0x0200 != 0 { one } else { zero };
    let table = table.ok_or(DAMAGED)?;
    let parts = Parts { main: &main, table: &table };
    let (text, pieces) = parts.text().ok_or(DAMAGED)?;
    let count = |at: usize| long(&main, at).map_or(0, |count| count as usize).min(text.len());
    // The body, then the notes', headers', macros', comments' and endnotes' own texts, one after another.
    let body = count(0x4C);
    let headers_at = body + count(0x50);
    let comments_at = headers_at + count(0x54) + count(0x58);
    let ends_at = comments_at + count(0x5C);
    let boxes = count(0x64) + count(0x68);

    let (letters, paragraphs) = (parts.stretches(12, false), parts.stretches(13, true));
    let fonts = parts.fonts();
    let (styles, usual) = parts.styles();
    let font = |index: u16| fonts.get(usize::from(index)).filter(|name| !name.is_empty()).cloned();
    let latin = font(usual[0]).unwrap_or_else(|| "Times New Roman".into());
    let base = TextLook { font: font(usual[1]).unwrap_or_else(|| latin.clone()), latin_font: latin, size: 1000, ..TextLook::default() };
    let mut notes = HashMap::new();
    for (end, marks, texts, at) in [(false, 2, 3, body), (true, 46, 47, ends_at)] {
        for (mark, range) in parts.stories(marks, 2, texts, at) {
            notes.insert(mark, (end, range));
        }
    }
    let (store, shapes) = parts.drawings();
    let mut flow = Flow::default();
    let lists = parts.lists(&mut flow);
    if boxes > 0 {
        flow.losses.insert(LOST_BOX_TEXT);
    }
    let header_places: Vec<usize> = parts.part(11).unwrap_or_default().chunks_exact(4).filter_map(|place| long(place, 0)).map(|place| headers_at + place as usize).collect();
    let facing = parts.part(31).and_then(|settings| settings.first()).is_some_and(|first| first & 1 != 0);
    let sections = parts.sections(body);
    let (comments, anchors) = (parts.comments(comments_at), parts.anchors());

    let mut reader = Reader {
        data, text, pieces, letters, paragraphs, styles, fonts, base, lists, counter: ListCounter::default(), notes, comments, memos: 0, anchors, shapes, store,
        fields: Vec::new(), page: PageSetup::default(), flow, depth: 0, main,
    };
    for (index, (range, changes)) in sections.into_iter().enumerate() {
        reader.section(index, range, &changes, &header_places, facing);
    }
    Ok(reader.flow)
}

impl Reader {
    fn section(&mut self, index: usize, range: Range<usize>, changes: &[u8], headers: &[usize], facing: bool) {
        let mut page = PageSetup { width: 61_200, height: 79_200, left: 9000, right: 9000, top: 7200, bottom: 7200, header: 3600, footer: 3600, columns: 1, column_gap: 3600 };
        let (mut gutter, mut continuous, mut restart, mut number) = (0, false, false, 1u32);
        each_change(changes, &mut |code, value| {
            let count = short(value, 0).unwrap_or(0);
            let (length, signed) = (twips(i32::from(count)), twips(signed(value, 0).unwrap_or(0)));
            let first = value.first().copied().unwrap_or(0);
            match code {
                0xB01F => page.width = length.max(7200),
                0xB020 => page.height = length.max(7200),
                0xB021 => page.left = length,
                0xB022 => page.right = length,
                0x9023 => page.top = signed.abs(),
                0x9024 => page.bottom = signed.abs(),
                0xB025 => gutter = length,
                0xB017 => page.header = length,
                0xB018 => page.footer = length,
                0x500B => page.columns = count.min(44) + 1,
                0x900C => page.column_gap = signed.max(0),
                0x3009 => continuous = first == 0,
                0x3011 => restart = first != 0,
                0x501C => number = u32::from(count),
                0x7044 => number = long(value, 0).unwrap_or(1),
                _ => {}
            }
        });
        page.left += gutter;
        page.header = page.header.min(page.top);
        page.footer = page.footer.min(page.bottom);
        if page.columns == 1 {
            page.column_gap = 0;
        }
        self.page = page.clone();
        let mut section = FlowSection { page, first_page_number: restart.then_some(number.max(1)), ..FlowSection::default() };
        // Six texts part the notes; each section then has its even and odd headers, its even and
        // odd footers, and the first page's two.
        let first = 6 + index * 6;
        for (place, footer, kind) in [(0, false, PageKind::Even), (1, false, PageKind::Odd), (2, true, PageKind::Even), (3, true, PageKind::Odd)] {
            if kind == PageKind::Even && !facing {
                continue;
            }
            let kind = if facing { kind } else { PageKind::Both };
            let own = headers.get(first + place).zip(headers.get(first + place + 1)).map(|(from, to)| *from..*to).filter(|range| !range.is_empty());
            let blocks = match own {
                Some(range) => {
                    let mut blocks = self.aside(range);
                    // Each ends with a mark more than it shows.
                    if blocks.len() > 1 && matches!(blocks.last(), Some(Block::Paragraph(last)) if last.is_empty()) {
                        blocks.pop();
                    }
                    Some(blocks)
                }
                // One without text is the same as in the section before.
                None => self.flow.sections.last().and_then(|last| {
                    let list = if footer { &last.footers } else { &last.headers };
                    list.iter().find(|(known, _)| *known == kind).map(|(_, blocks)| blocks.clone())
                }),
            };
            let list = if footer { &mut section.footers } else { &mut section.headers };
            list.extend(blocks.map(|blocks| (kind, blocks)));
        }
        section.blocks = self.story(range);
        let goes_on = continuous && self.flow.sections.last().is_some_and(|last| last.page == section.page);
        if let (true, Some(last)) = (goes_on, self.flow.sections.last_mut()) {
            last.blocks.append(&mut section.blocks);
        } else {
            self.flow.sections.push(section);
        }
    }

    /// A text beside the body: a header, a note or a comment.
    fn aside(&mut self, range: Range<usize>) -> Vec<Block> {
        if self.depth > 3 {
            return Vec::new();
        }
        self.depth += 1;
        let fields = std::mem::take(&mut self.fields);
        let blocks = self.story(range);
        self.fields = fields;
        self.depth -= 1;
        blocks
    }

    /// The paragraphs and tables of letters `range`.
    fn story(&mut self, range: Range<usize>) -> Vec<Block> {
        let end = range.end.min(self.text.len());
        let mut levels = vec![Level::default()];
        let mut start = range.start;
        while start < end {
            // A page break ends a paragraph only where its section ends.
            let mark = (start..end).find(|at| matches!(self.text[*at], 0x0D | 0x07) || (self.text[*at] == 0x0C && at + 1 == end)).unwrap_or(end);
            let last = mark.min(end - 1);
            let (setup, style) = self.setup(last);
            let depth = if setup.in_table || setup.depth > 0 { setup.depth.clamp(1, 20) } else { 0 };
            close(&mut levels, depth);
            while levels.len() <= depth {
                levels.push(Level::default());
            }
            let row_end = if depth > 1 { setup.inner_row_end } else { depth == 1 && setup.row_end };
            let cell_end = if depth > 1 { setup.inner_cell_end } else { depth == 1 && self.text[last] == 0x07 };
            if row_end {
                let row = self.row(last);
                let level = &mut levels[depth];
                let cells = std::mem::take(&mut level.cells);
                level.blocks.clear();
                if !cells.is_empty() {
                    level.rows.push((row, cells));
                }
            } else {
                let mut made = self.paragraph(start..mark, last, setup, style);
                let level = &mut levels[depth];
                level.blocks.append(&mut made);
                if cell_end {
                    let blocks = std::mem::take(&mut level.blocks);
                    level.cells.push(blocks);
                }
            }
            start = mark + 1;
        }
        close(&mut levels, 0);
        levels.pop().map(|level| level.blocks).unwrap_or_default()
    }

    /// The place of letter `at` in the WordDocument stream, and its piece.
    fn place(&self, at: usize) -> Option<(u32, &Piece)> {
        let piece = self.pieces.get(self.pieces.partition_point(|piece| piece.to <= at)).filter(|piece| piece.from <= at)?;
        let letters = (at - piece.from) as u32;
        Some((piece.place + if piece.narrow { letters } else { letters * 2 }, piece))
    }

    /// The stretch of paragraph properties `place` is in.
    fn paragraph_stretch(&self, place: u32) -> Option<&Stretch> {
        self.paragraphs.get(self.paragraphs.partition_point(|stretch| stretch.to <= place)).filter(|stretch| stretch.from <= place)
    }

    /// The styles `index` is based on, the furthest first, and itself.
    fn chain(&self, index: u16) -> Vec<&Style> {
        let mut found = Vec::new();
        let mut next = index;
        while let Some(style) = self.styles.get(usize::from(next)) {
            found.push(style);
            next = style.base;
            if found.len() > 20 {
                break;
            }
        }
        found.reverse();
        found
    }

    /// How the paragraph whose mark is letter `at` looks, and its style.
    fn setup(&self, at: usize) -> (Setup, u16) {
        let Some((place, piece)) = self.place(at) else { return (Setup::default(), 0) };
        let stretch = self.paragraph_stretch(place);
        let style = stretch.map_or(0, |stretch| stretch.style);
        let own = stretch.and_then(|stretch| self.main.get(stretch.changes.clone())).unwrap_or_default();
        let plain = || Setup {
            look: ParagraphLook { align: Align::Left, line: LineSpacing::Percent(120), widow_control: true, ..ParagraphLook::default() }, ..Setup::default()
        };
        let chain = self.chain(style);
        let mut styled = plain();
        for style in &chain {
            self.change_paragraph(&style.paragraph, &mut styled, 0);
        }
        let mut named = styled.clone();
        self.change_paragraph(own, &mut named, 0);
        self.change_paragraph(&piece.changes, &mut named, 0);
        let Some(level) = self.list_level(named.list) else { return (headed(named, &chain), style) };
        // A list's own indents come before those of whoever names the list: the style or the paragraph.
        let by_style = self.list_level(styled.list).is_some();
        let mut setup = plain();
        if by_style {
            self.change_paragraph(level, &mut setup, 0);
        }
        for style in &chain {
            self.change_paragraph(&style.paragraph, &mut setup, 0);
        }
        if !by_style {
            self.change_paragraph(level, &mut setup, 0);
        }
        self.change_paragraph(own, &mut setup, 0);
        self.change_paragraph(&piece.changes, &mut setup, 0);
        (headed(setup, &chain), style)
    }

    fn list(&self, number: u16) -> Option<&ListLooks> {
        self.lists.get(usize::from(number.checked_sub(1)?))?.as_ref()
    }

    /// The paragraph changes of a list's level.
    fn list_level(&self, (list, level): (u16, u8)) -> Option<&[u8]> {
        let (_, levels) = self.list(list)?;
        levels.get(usize::from(level)).or(levels.last()).map(Vec::as_slice)
    }

    fn change_paragraph(&self, changes: &[u8], setup: &mut Setup, depth: usize) {
        each_change(changes, &mut |code, value| {
            let first = value.first().copied().unwrap_or(0);
            let length = twips(signed(value, 0).unwrap_or(0));
            let look = &mut setup.look;
            match code {
                0x2403 | 0x2461 => look.align = match first {
                    1 => Align::Center,
                    2 => Align::Right,
                    3 | 7 | 8 => Align::Justify,
                    4 => Align::Distribute,
                    _ => Align::Left,
                },
                0x2405 => look.keep_lines = first != 0,
                0x2406 => look.keep_with_next = first != 0,
                0x2407 => look.page_break_before = first != 0,
                0x2431 => look.widow_control = first != 0,
                0x840E | 0x845D => look.right = length,
                0x840F | 0x845E => look.left = length,
                0x8411 | 0x8460 => look.indent = length,
                0xA413 => look.before = length.max(0),
                0xA414 => look.after = length.max(0),
                0x6412 => {
                    let (line, many) = (signed(value, 0).unwrap_or(240), signed(value, 2).unwrap_or(1));
                    look.line = if many != 0 {
                        // A line is 240; Hangul's percent counts from the letters' size.
                        LineSpacing::Percent((f64::from(line) / 240.0 * 120.0).round().clamp(10.0, 1000.0) as i32)
                    } else if line < 0 {
                        LineSpacing::Fixed(twips(-line))
                    } else {
                        LineSpacing::AtLeast(twips(line))
                    };
                }
                0x2640 => setup.outline = Some(first),
                0x260A => setup.list.1 = first.min(8),
                0x460B => setup.list.0 = short(value, 0).unwrap_or(0),
                0xC60D | 0xC615 => change_tabs(value, code == 0xC615, &mut look.tabs),
                0x6424..=0x6427 | 0xC64E..=0xC651 => {
                    let side = match code { 0x6424 | 0xC64E => 2, 0x6425 | 0xC64F => 0, 0x6426 | 0xC650 => 3, _ => 1 };
                    look.borders[side] = border(value);
                }
                0x442D | 0xC64D => look.fill = shading(value),
                0x2416 => setup.in_table = first != 0,
                0x2417 => setup.row_end = first != 0,
                0x6649 => setup.depth = long(value, 0).unwrap_or(0).min(20) as usize,
                0x244B => setup.inner_cell_end = first != 0,
                0x244C => setup.inner_row_end = first != 0,
                0x6645 | 0x6646 if depth < 2 => {
                    if let Some(more) = self.far_changes(value) {
                        self.change_paragraph(more, setup, depth + 1);
                    }
                }
                _ => {}
            }
        });
    }

    /// Changes too long to stand with the paragraph's, in the Data stream.
    fn far_changes(&self, value: &[u8]) -> Option<&[u8]> {
        let at = long(value, 0)? as usize;
        let length = usize::from(short(&self.data, at)?);
        self.data.get(at + 2..at + 2 + length)
    }

    /// The row whose end is letter `at`.
    fn row(&self, at: usize) -> RowSetup {
        let mut setup = RowSetup::default();
        let Some((place, piece)) = self.place(at) else { return setup };
        let own = self.paragraph_stretch(place).and_then(|stretch| self.main.get(stretch.changes.clone())).unwrap_or_default();
        self.change_row(own, &mut setup, 0);
        self.change_row(&piece.changes, &mut setup, 0);
        if let Some(gap) = setup.gap {
            for cell in &mut setup.row.ends {
                (cell.margins[0], cell.margins[1]) = (Some(gap), Some(gap));
            }
        }
        setup
    }

    fn change_row(&self, changes: &[u8], setup: &mut RowSetup, depth: usize) {
        each_change(changes, &mut |code, value| {
            let first = value.first().copied().unwrap_or(0);
            let row = &mut setup.row;
            match code {
                0xD608 => define_cells(value, row),
                0x9407 => row.height = twips(signed(value, 0).unwrap_or(0)).abs(),
                0x3404 => row.header = first != 0,
                0x5400 | 0x548A => row.align = match first { 1 => Align::Center, 2 => Align::Right, _ => Align::Left },
                0x9602 => setup.gap = Some(twips(signed(value, 0).unwrap_or(0)).clamp(0, 5000)),
                // The later cells of a row of many have lists of their own.
                0xD612 | 0xD616 | 0xD60C | 0xD609 => {
                    let start = match code { 0xD616 => 22, 0xD60C => 44, _ => 0 };
                    for (cell, value) in row.ends.iter_mut().skip(start).zip(value.chunks_exact(if code == 0xD609 { 2 } else { 10 })) {
                        cell.fill = shading(value);
                    }
                }
                0xD613 | 0xD605 => {
                    // Top, left, bottom, right, across, up and down.
                    for (index, line) in value.chunks_exact(if code == 0xD613 { 8 } else { 4 }).enumerate().take(6) {
                        setup.lines[[2, 0, 3, 1, 5, 4][index]] = border(line);
                    }
                }
                0xD62F | 0xD620 if value.len() > 3 => {
                    for cell in some_cells(value, row) {
                        for (bit, side) in [(1, 2), (2, 0), (4, 3), (8, 1)] {
                            if value[2] & bit != 0 {
                                cell.borders[side] = border(&value[3..]);
                            }
                        }
                    }
                }
                0xD62B => {
                    if let (Some(cell), Some(merge)) = (row.ends.get_mut(usize::from(first)), value.get(1)) {
                        (cell.merge_first, cell.merge_next) = (*merge == 3, *merge == 1);
                    }
                }
                0xD62C if value.len() > 2 => {
                    for cell in some_cells(value, row) {
                        cell.vertical = vertical(u16::from(value[2]));
                    }
                }
                0x6645 | 0x6646 if depth < 2 => {
                    if let Some(more) = self.far_changes(value) {
                        self.change_row(more, setup, depth + 1);
                    }
                }
                _ => {}
            }
        });
    }

    // ---- letters ----

    /// How text in `style` looks before its own changes.
    fn styled(&self, style: u16) -> TextLook {
        let mut letters = Letters { look: self.base.clone(), ..Letters::default() };
        for style in self.chain(style) {
            let before = letters.look.clone();
            self.change_letters(&style.letters, &mut letters, &before, 0);
        }
        letters.look
    }

    /// Changes `letters`; a switch may mean "as the style" or "other than the style", which is `styled`.
    fn change_letters(&self, changes: &[u8], letters: &mut Letters, styled: &TextLook, depth: usize) {
        each_change(changes, &mut |code, value| {
            let first = value.first().copied().unwrap_or(0);
            let on = |usual: bool| match first { 0x80 => usual, 0x81 => !usual, value => value != 0 };
            let look = &mut letters.look;
            match code {
                0x0835 => look.bold = on(styled.bold),
                0x0836 => look.italic = on(styled.italic),
                0x0837 | 0x2A53 => look.strike = on(styled.strike),
                0x0838 => look.outline = on(styled.outline),
                0x0839 => look.shadow = on(styled.shadow),
                0x0858 => look.emboss = on(styled.emboss),
                0x0854 => look.engrave = on(styled.engrave),
                0x083C => letters.hidden = on(false),
                0x0800 => letters.deleted = first != 0,
                0x6A03 => letters.picture = long(value, 0),
                0x6A09 => letters.symbol = short(value, 0).zip(short(value, 2)),
                0x2A3E => look.underline = match first {
                    0 | 5 => Underline::None,
                    3 | 10 => Underline::Double,
                    4 | 20 => Underline::Dotted,
                    7 | 9 | 23 | 25 | 26 | 39 | 55 => Underline::Dashed,
                    11 | 27 | 43 => Underline::Wave,
                    _ => Underline::Single,
                },
                0x6877 => look.underline_color = color(value),
                0x2A42 => look.color = palette(first),
                0x6870 => look.color = color(value).unwrap_or(0),
                0x4A43 => look.size = (i32::from(short(value, 0).unwrap_or(20)) * 50).clamp(100, 409_600),
                0x2A48 => (look.superscript, look.subscript) = (first == 1, first == 2),
                0x4A4F => {
                    if let Some(name) = self.font(value) { look.latin_font = name; }
                }
                0x4A50 => {
                    if let Some(name) = self.font(value) { look.font = name; }
                }
                // Counted from the letters' size, as Hangul does.
                0x8840 => look.spacing = (twips(signed(value, 0).unwrap_or(0)) * 100 / look.size.max(100)).clamp(-50, 50),
                0x4852 => look.ratio = i32::from(short(value, 0).unwrap_or(100)).clamp(50, 200),
                0x4845 => look.offset = (-signed(value, 0).unwrap_or(0) * 5000 / look.size.max(100)).clamp(-100, 100),
                0x2A0C => look.shade = (first != 0).then(|| palette(first)),
                0x4866 | 0xCA71 => look.shade = shading(value),
                0x4A30 if depth == 0 => {
                    // A character style, over what the paragraph's says.
                    for style in self.chain(short(value, 0).unwrap_or(0)).into_iter().filter(|style| style.character) {
                        self.change_letters(&style.letters, letters, styled, depth + 1);
                    }
                }
                _ => {}
            }
        });
    }

    fn font(&self, value: &[u8]) -> Option<String> {
        self.fonts.get(usize::from(short(value, 0)?)).filter(|name| !name.is_empty()).cloned()
    }

    /// Letter `at` and those after it that look the same: where they end, and how they look.
    fn letters_at(&self, at: usize, styled: &TextLook) -> (usize, Letters) {
        let mut letters = Letters { look: styled.clone(), ..Letters::default() };
        let Some((place, piece)) = self.place(at) else { return (at + 1, letters) };
        let mut end = piece.to;
        if let Some(stretch) = self.letters.get(self.letters.partition_point(|stretch| stretch.to <= place)) {
            let inside = stretch.from <= place;
            let until = if inside { stretch.to } else { stretch.from };
            let count = (until - place).div_ceil(if piece.narrow { 1 } else { 2 }) as usize;
            end = end.min(at + count.max(1));
            if inside {
                self.change_letters(self.main.get(stretch.changes.clone()).unwrap_or_default(), &mut letters, styled, 0);
            }
        }
        self.change_letters(&piece.changes, &mut letters, styled, 0);
        (end, letters)
    }

    /// The paragraph of letters `range` whose mark is letter `mark`; several when pages break inside it.
    fn paragraph(&mut self, range: Range<usize>, mark: usize, setup: Setup, style: u16) -> Vec<Block> {
        let styled = self.styled(style);
        let own = self.letters_at(mark, &styled).1.look;
        // Other names of a style follow its own after a comma.
        let name = self.styles.get(usize::from(style)).filter(|style| style.built_in != 0)
            .map(|style| style.name.split(',').next().unwrap_or_default().to_owned()).unwrap_or_default();
        let mut paragraph = FlowParagraph { style: hanging(setup.look), style_name: name, outline: setup.outline, look: own, ..FlowParagraph::default() };
        let (list, level) = setup.list;
        if let Some(index) = self.list(list).map(|(index, _)| *index) {
            let (marker, number) = self.counter.next(index, &self.flow.lists[index], level);
            if !marker.trim().is_empty() {
                paragraph.list = Some(ListMark { list: index, level, marker, number });
            }
        }
        let mut done = Vec::new();
        let mut at = range.start;
        while at < range.end {
            let (end, letters) = self.letters_at(at, &styled);
            let end = end.min(range.end).max(at + 1);
            let units: Vec<u16> = self.text[at..end].to_vec();
            let mut held: Vec<u16> = Vec::new();
            for (index, unit) in units.into_iter().enumerate() {
                let symbol = unit == 0x28 && letters.symbol.is_some();
                if unit >= 0x20 && !symbol && !self.notes.contains_key(&(at + index)) {
                    held.push(unit);
                    continue;
                }
                self.write(&mut held, &letters, &mut paragraph);
                self.control(unit, at + index, &letters, &mut paragraph, &mut done);
            }
            self.write(&mut held, &letters, &mut paragraph);
            at = end;
        }
        done.push(Block::Paragraph(paragraph));
        done
    }

    /// Adds the text gathered in `held`, unless it is hidden or a field's instruction.
    fn write(&mut self, held: &mut Vec<u16>, letters: &Letters, paragraph: &mut FlowParagraph) {
        if held.is_empty() {
            return;
        }
        let text = String::from_utf16_lossy(&std::mem::take(held));
        if let Some((instruction, shown, _)) = self.fields.last_mut()
            && !*shown
        {
            instruction.push_str(&text);
            return;
        }
        if !letters.hidden && !letters.deleted && !self.unshown() {
            push_text(&mut paragraph.inlines, &text, letters.look.clone());
        }
    }

    /// Whether what stands here is not shown: part of an instruction, or a number made anew on each page.
    fn unshown(&self) -> bool {
        self.fields.iter().any(|(instruction, shown, _)| !shown || matches!(field_kind(instruction), Field::Page | Field::Pages))
    }

    /// A letter that is not text.
    fn control(&mut self, unit: u16, at: usize, letters: &Letters, paragraph: &mut FlowParagraph, done: &mut Vec<Block>) {
        let look = || letters.look.clone();
        match unit {
            0x13 => return self.fields.push((String::new(), false, false)),
            0x14 => {
                let Some((instruction, shown, linked)) = self.fields.last_mut() else { return };
                *shown = true;
                if let Field::Link(target) = field_kind(instruction) {
                    *linked = true;
                    paragraph.inlines.push(Inline::LinkStart(target));
                }
                return;
            }
            0x15 => {
                let Some((instruction, _, linked)) = self.fields.pop() else { return };
                match field_kind(&instruction) {
                    _ if linked => paragraph.inlines.push(Inline::LinkEnd),
                    _ if self.unshown() => {}
                    Field::Page => paragraph.inlines.push(Inline::PageNumber(look())),
                    Field::Pages => paragraph.inlines.push(Inline::PageCount(look())),
                    _ => {}
                }
                return;
            }
            _ => {}
        }
        if letters.hidden || letters.deleted || self.unshown() {
            return;
        }
        if let Some((end, range)) = self.notes.get(&at).cloned() {
            let mut blocks = self.aside(range);
            // The space after the note's own mark.
            if let Some(Block::Paragraph(first)) = blocks.first_mut()
                && let Some(Inline::Text(text, _)) = first.inlines.first_mut()
            {
                *text = text.trim_start().to_owned();
            }
            paragraph.inlines.push(Inline::Note { end, blocks, look: TextLook { superscript: false, ..look() } });
            return;
        }
        match unit {
            0x09 => paragraph.inlines.push(Inline::Tab(look())),
            0x0B => paragraph.inlines.push(Inline::LineBreak(look())),
            0x1E => push_text(&mut paragraph.inlines, "\u{2011}", look()),
            0x1F => push_text(&mut paragraph.inlines, "\u{AD}", look()),
            0x0C | 0x0E => {
                // What follows the break is a paragraph of its own.
                let rest = FlowParagraph {
                    inlines: Vec::new(), list: None, outline: None, page_break: unit == 0x0C, column_break: unit == 0x0E, ..paragraph.clone()
                };
                let before = std::mem::replace(paragraph, rest);
                if !before.is_empty() || before.page_break {
                    done.push(Block::Paragraph(before));
                }
            }
            0x28 => {
                if let Some((font, letter)) = letters.symbol {
                    let mut own = look();
                    // A letter of a symbol font's private area becomes the one it looks like.
                    if !(0xF000..=0xF0FF).contains(&letter)
                        && let Some(name) = self.fonts.get(usize::from(font))
                    {
                        (own.font, own.latin_font) = (name.clone(), name.clone());
                    }
                    let letter = char::from_u32(u32::from(letter)).map_or('?', readable_bullet);
                    push_text(&mut paragraph.inlines, &letter.to_string(), own);
                }
            }
            0x05 => {
                if let Some((author, range)) = self.comments.get(&at).cloned() {
                    let blocks = self.aside(range);
                    self.memos += 1;
                    paragraph.inlines.push(Inline::MemoStart(FlowMemo { id: self.memos, author, date: String::new(), blocks }));
                    paragraph.inlines.push(Inline::MemoEnd(self.memos));
                }
            }
            0x01 => {
                if let Some(place) = letters.picture {
                    match self.inline_picture(place as usize) {
                        Some(picture) => paragraph.inlines.push(Inline::Picture(picture)),
                        None => { self.flow.losses.insert(LOST_SHAPES); }
                    }
                }
            }
            0x08 => match self.placed_picture(at) {
                Some(picture) => paragraph.inlines.push(Inline::Picture(picture)),
                None => { self.flow.losses.insert(LOST_SHAPES); }
            },
            _ => {}
        }
    }

    // ---- pictures ----

    fn add_picture(&mut self, kind: &str, data: Vec<u8>, size: (i32, i32)) -> Option<usize> {
        let data = with_file_header(data, kind, size);
        let extension = image_extension(&data)?;
        Some(self.flow.add_image(data, extension))
    }

    /// The picture at `place` of the Data stream, which stands in the line.
    fn inline_picture(&mut self, place: usize) -> Option<FlowPicture> {
        let whole = self.data.get(place..)?;
        let (length, head, kind) = (long(whole, 0)? as usize, usize::from(short(whole, 4)?), short(whole, 6)?);
        let goal = (i32::from(short(whole, 28)?), i32::from(short(whole, 30)?));
        let scale = |at: usize| short(whole, at).map(i64::from).filter(|scale| *scale > 0).unwrap_or(1000);
        let scales = (scale(32), scale(34));
        // Kept left, top, right, bottom.
        let cuts = [36, 40, 38, 42].map(|at| signed(whole, at).unwrap_or(0));
        let mut body = whole.get(head..length.min(whole.len()))?;
        // A linked picture names its file first.
        if kind == 0x66 {
            let name = usize::from(*body.first()?);
            body = body.get(1 + name..)?;
        }
        let (kind, data) = records(body).into_iter().filter(|(kind, ..)| matches!(kind, 0xF007 | 0xF01A..=0xF02A))
            .find_map(|(kind, instance, inside)| blip(kind, instance, inside, &self.main))?;
        let part = |cut: i32, whole: i32| if whole > 0 { (i64::from(cut.max(0)) * 1000 / i64::from(whole)).min(999) as i32 } else { 0 };
        let crop = [part(cuts[0], goal.0), part(cuts[1], goal.0), part(cuts[2], goal.1), part(cuts[3], goal.1)];
        let crop = if crop[0] + crop[1] < 1000 && crop[2] + crop[3] < 1000 { crop } else { [0; 4] };
        let shown = |goal: i32, cut: i32, scale: i64| (i64::from(twips(goal)) * i64::from(1000 - cut) / 1000 * scale / 1000).clamp(0, 1_000_000) as i32;
        let (width, height) = (shown(goal.0, crop[0] + crop[1], scales.0), shown(goal.1, crop[2] + crop[3], scales.1));
        let image = self.add_picture(kind, data, (width, height))?;
        let natural = natural_size(image_size(&self.flow.images[image].data).unwrap_or((200, 200)), self.page.column_width());
        Some(FlowPicture { image, width: if width > 0 { width } else { natural.0 }, height: if height > 0 { height } else { natural.1 }, crop, ..FlowPicture::default() })
    }

    /// The picture of the drawing object that hangs on letter `at`, off the line.
    fn placed_picture(&mut self, at: usize) -> Option<FlowPicture> {
        let anchor = self.anchors.iter().copied().find(|anchor| anchor.at == at)?;
        let (kind, data) = self.store.get(*self.shapes.get(&anchor.shape)?)?.clone()?;
        let [left, top, right, bottom] = anchor.sides.map(|side| twips(side.clamp(-100_000, 100_000)));
        let (width, height) = ((right - left).max(100), (bottom - top).max(100));
        let image = self.add_picture(kind, data, (width, height))?;
        // Across: from the margin, the page or the column. Down: from the margin, the page or the text.
        let (across, down, wrap) = (anchor.flags >> 1 & 3, anchor.flags >> 3 & 3, anchor.flags >> 5 & 15);
        let from_paper = down < 2;
        let aside = match (from_paper, across == 1) {
            (true, false) => self.page.left,
            (false, true) => -self.page.left,
            _ => 0,
        };
        let wrap = match wrap {
            1 => Wrap::TopAndBottom,
            3 if anchor.flags & 1 << 14 != 0 => Wrap::Behind,
            3 => Wrap::InFront,
            _ => Wrap::Square,
        };
        let place = PicturePlace { x: left + aside, y: top + if down == 0 { self.page.top } else { 0 }, from_paper, wrap };
        Some(FlowPicture { image, width, height, place: Some(place), ..FlowPicture::default() })
    }
}

/// The built-in headings are outline levels without saying so.
fn headed(mut setup: Setup, chain: &[&Style]) -> Setup {
    if setup.outline.is_none() {
        setup.outline = chain.iter().rev().find(|style| (1..=9).contains(&style.built_in)).map(|style| style.built_in as u8 - 1);
    }
    setup.outline = setup.outline.filter(|level| *level < 9);
    setup
}

fn vertical(kind: u16) -> CellAlign {
    match kind {
        1 => CellAlign::Center,
        2 => CellAlign::Bottom,
        _ => CellAlign::Top,
    }
}

/// The cells a change names by the first one and the one after the last.
fn some_cells<'a>(value: &[u8], row: &'a mut Row) -> &'a mut [CellSetup] {
    let end = usize::from(value[1]).min(row.ends.len());
    let start = usize::from(value[0]).min(end);
    &mut row.ends[start..end]
}

/// The edges of a row's cells, then twenty bytes on each: how it is merged and its lines.
fn define_cells(value: &[u8], row: &mut Row) {
    let count = usize::from(value.first().copied().unwrap_or(0));
    let edge = |index: usize| signed(value, 1 + index * 2).map(twips);
    row.left = edge(0).unwrap_or(0);
    let looks = 1 + (count + 1) * 2;
    let mut first = 0;
    row.ends = (0..count).filter_map(|index| {
        let mut cell = CellSetup { end: edge(index + 1)?, ..CellSetup::default() };
        let Some(look) = value.get(looks + index * 20..looks + index * 20 + 20) else { return Some(cell) };
        let flags = short(look, 0)?;
        let (across, down) = (flags & 3, flags >> 5 & 3);
        (cell.merge_next, cell.merge_first) = (down == 1, down >= 2);
        cell.vertical = vertical(flags >> 7 & 3);
        // Kept top, left, bottom, right.
        cell.borders = [border(&look[8..12]), border(&look[16..20]), border(&look[4..8]), border(&look[12..16])];
        // The first of the cells joined across holds the text; another set begins where its mark comes again.
        if across == 0 {
            first = 0;
        } else if first == 0 || across == first {
            first = across;
            cell.across_first = true;
        } else {
            cell.across_next = true;
        }
        Some(cell)
    }).collect();
}

/// Tabs taken away and tabs set; a long list also tells how near the ones taken away may be.
fn change_tabs(value: &[u8], near: bool, tabs: &mut Vec<TabStop>) {
    let cleared = usize::from(value.first().copied().unwrap_or(0));
    for index in 0..cleared {
        let Some(position) = signed(value, 1 + index * 2).map(twips) else { return };
        let room = if near { twips(signed(value, 1 + (cleared + index) * 2).unwrap_or(0)).max(125) } else { 125 };
        tabs.retain(|stop| (stop.position - position).abs() > room);
    }
    let at = 1 + cleared * if near { 4 } else { 2 };
    let count = usize::from(value.get(at).copied().unwrap_or(0));
    for index in 0..count {
        let (Some(position), Some(look)) = (signed(value, at + 1 + index * 2).map(twips), value.get(at + 1 + count * 2 + index)) else { break };
        let kind = match look & 7 {
            0 => TabKind::Left,
            1 => TabKind::Center,
            2 => TabKind::Right,
            3 => TabKind::Decimal,
            _ => continue,
        };
        tabs.retain(|stop| stop.position != position);
        tabs.push(TabStop { position, kind, dotted: look >> 3 & 7 != 0 });
    }
    tabs.sort_by_key(|stop| stop.position);
}

/// Makes tables of the rows deeper than `depth` and puts them in the cell around them.
fn close(levels: &mut Vec<Level>, depth: usize) {
    while levels.len() > depth + 1 {
        let Some(mut level) = levels.pop() else { return };
        let Some(outer) = levels.last_mut() else { return };
        let count = level.rows.len();
        if count > 0 {
            let rows = std::mem::take(&mut level.rows).into_iter().enumerate()
                .map(|(index, (setup, cells))| (lined(setup, index == 0, index + 1 == count), cells)).collect();
            outer.blocks.push(Block::Table(table(rows)));
        }
        // A cell or row without its end still has its text.
        for mut cell in std::mem::take(&mut level.cells) {
            outer.blocks.append(&mut cell);
        }
        outer.blocks.append(&mut level.blocks);
    }
}

/// The row with the table's own lines where its cells have none.
fn lined(setup: RowSetup, first: bool, last: bool) -> Row {
    let RowSetup { mut row, lines: [left, right, top, bottom, between, across], .. } = setup;
    let count = row.ends.len();
    for (index, cell) in row.ends.iter_mut().enumerate() {
        let usual = [
            if index == 0 { left } else { between }, if index + 1 == count { right } else { between }, if first { top } else { across }, if last { bottom } else { across },
        ];
        for (own, usual) in cell.borders.iter_mut().zip(usual) {
            if !own.shown() {
                *own = usual;
            }
        }
    }
    row
}

#[cfg(test)]
mod tests {
    use super::*;

    fn put(data: &mut [u8], at: usize, value: &[u8]) {
        data[at..at + value.len()].copy_from_slice(value);
    }

    /// A page of property changes: where the stretches begin and end, and what each changes.
    fn page(bounds: &[u32], changes: &[Vec<u8>], paragraph: bool) -> Vec<u8> {
        let mut page = vec![0u8; 512];
        let mut free = 510;
        for (index, bound) in bounds.iter().enumerate() {
            put(&mut page, index * 4, &bound.to_le_bytes());
        }
        for (index, list) in changes.iter().enumerate() {
            if list.is_empty() && !paragraph {
                continue;
            }
            // A paragraph's says its style first, and counts in pairs after a zero.
            let mut own = if paragraph { [&[0u8, 0][..], list].concat() } else { list.clone() };
            own.resize(own.len().next_multiple_of(if paragraph { 2 } else { 1 }), 0);
            let head = if paragraph { vec![0, (own.len() / 2) as u8] } else { vec![own.len() as u8] };
            let whole = [head, own].concat();
            free = (free - whole.len()) & !1;
            put(&mut page, free, &whole);
            page[bounds.len() * 4 + index * if paragraph { 13 } else { 1 }] = (free / 2) as u8;
        }
        page[511] = changes.len() as u8;
        page
    }

    /// The streams of a document: a heading in bold, a table of one cell, and a last line.
    fn streams() -> (Vec<u8>, Vec<u8>) {
        let text: Vec<u16> = "굵게 글\r칸\u{7}\u{7}끝\r".encode_utf16().collect();
        let place = |letter: u32| 0x600 + letter * 2;
        let mut main = vec![0u8; 0x600];
        main.extend(text.iter().flat_map(|unit| unit.to_le_bytes()));
        main.resize(0x800, 0);
        let bold = vec![0x35, 0x08, 1, 0x43, 0x4A, 24, 0];
        main.extend(page(&[place(0), place(2), place(10)], &[bold, Vec::new()], false));
        let line = [8u8, 1, 1, 0];
        let cell = [&[0u8; 4][..], &line, &line, &line, &line].concat();
        let row = [&[0x16u8, 0x24, 1, 0x17, 0x24, 1, 0x08, 0xD6, 26, 0, 1, 0, 0, 0xD0, 0x07][..], &cell].concat();
        main.extend(page(
            &[place(0), place(5), place(7), place(8), place(10)],
            &[vec![0x61, 0x24, 1], vec![0x16, 0x24, 1], row, Vec::new()], true,
        ));
        let mut table = vec![0u8; 4];
        let mut part = |index: usize, bytes: &[u8]| {
            put(&mut main, 0x9A + index * 8, &(table.len() as u32).to_le_bytes());
            put(&mut main, 0x9E + index * 8, &(bytes.len() as u32).to_le_bytes());
            table.extend_from_slice(bytes);
        };
        let words = |values: &[u32]| values.iter().flat_map(|value| value.to_le_bytes()).collect::<Vec<u8>>();
        // One piece, its place and no modifier.
        let pieces = [words(&[0, 10]), vec![0, 0], words(&[0x600]), vec![0, 0]].concat();
        part(33, &[vec![2], words(&[pieces.len() as u32]), pieces].concat());
        part(12, &words(&[place(0), place(10), 4]));
        part(13, &words(&[place(0), place(10), 5]));
        put(&mut main, 0, &0xA5ECu16.to_le_bytes());
        put(&mut main, 2, &0x00C1u16.to_le_bytes());
        put(&mut main, 10, &0x0200u16.to_le_bytes());
        put(&mut main, 0x4C, &10u32.to_le_bytes());
        (main, table)
    }

    #[test]
    fn text_letters_and_tables_are_read() {
        let (main, table) = streams();
        let flow = read_streams(main, Some(table), None, Vec::new()).unwrap();
        let [Block::Paragraph(first), Block::Table(table), Block::Paragraph(last)] = &flow.sections[0].blocks[..] else {
            panic!("{:?}", flow.sections[0].blocks)
        };
        assert_eq!((first.text().as_str(), last.text().as_str(), first.style.align), ("굵게 글", "끝", Align::Center));
        let [Inline::Text(bold, strong), Inline::Text(rest, plain)] = &first.inlines[..] else { panic!("{:?}", first.inlines) };
        assert_eq!((bold.as_str(), strong.bold, strong.size), ("굵게", true, 1200));
        assert_eq!((rest.as_str(), plain.bold, plain.size), (" 글", false, 1000));
        assert_eq!((table.rows, table.columns.as_slice()), (1, &[10_000][..]));
        let Block::Paragraph(inside) = &table.cells[0].blocks[0] else { panic!("the cell's text") };
        assert_eq!(inside.text(), "칸");
        assert!(table.cells[0].borders.iter().all(Edge::shown));
    }

    #[test]
    fn locked_and_older_files_are_refused_with_a_reason() {
        let (main, table) = streams();
        let told = |at: usize, value: u16| {
            let mut main = main.clone();
            put(&mut main, at, &value.to_le_bytes());
            read_streams(main, Some(table.clone()), None, Vec::new()).err()
        };
        assert_eq!(told(10, 0x0300), Some(LOCKED));
        assert_eq!(told(2, 0x0065), Some(OLDER));
        assert_eq!(told(0, 0xA5DC), Some(OLDER));
        assert_eq!(told(0, 0x1234), Some(NOT_WORD));
        assert_eq!(told(10, 0), Some(DAMAGED));
    }
}
