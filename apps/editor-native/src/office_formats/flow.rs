//! The document as other programs' formats see it: sections of paragraphs, tables and pictures.
//! Every length is in HWPUNIT (1/100 pt), every colour is 0xRRGGBB.
use std::collections::BTreeSet;

/// 1 mm in HWPUNIT.
pub const MM: f64 = 7200.0 / 25.4;

#[derive(Debug, Clone, Default)]
pub struct Flow {
    pub title: String,
    pub sections: Vec<FlowSection>,
    pub images: Vec<FlowImage>,
    pub lists: Vec<ListDefinition>,
    /// What could not be carried, in the words shown to the user.
    pub losses: BTreeSet<&'static str>,
}

#[derive(Debug, Clone, Default)]
pub struct FlowImage {
    pub data: Vec<u8>,
    /// png, jpg, gif, bmp, tif, emf or wmf.
    pub extension: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PageSetup {
    /// The paper as it lies, so width is the longer side of a landscape page.
    pub width: i32,
    pub height: i32,
    pub left: i32,
    pub right: i32,
    /// From the paper's edge to the body, the header's room included.
    pub top: i32,
    pub bottom: i32,
    /// From the paper's edge to the header and footer text.
    pub header: i32,
    pub footer: i32,
    pub columns: u16,
    pub column_gap: i32,
}

impl Default for PageSetup {
    fn default() -> Self {
        Self {
            width: 59528, height: 84186, left: 8504, right: 8504, top: 9920, bottom: 8504, header: 5668, footer: 4252,
            columns: 1, column_gap: 0,
        }
    }
}

impl PageSetup {
    pub fn landscape(&self) -> bool {
        self.width > self.height
    }

    pub fn text_width(&self) -> i32 {
        (self.width - self.left - self.right).max(2834)
    }

    pub fn column_width(&self) -> i32 {
        let columns = i32::from(self.columns.max(1));
        ((self.text_width() - self.column_gap * (columns - 1)) / columns).max(1417)
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum PageKind {
    #[default]
    Both,
    Even,
    Odd,
}

#[derive(Debug, Clone, Default)]
pub struct FlowSection {
    pub page: PageSetup,
    pub headers: Vec<(PageKind, Vec<Block>)>,
    pub footers: Vec<(PageKind, Vec<Block>)>,
    pub blocks: Vec<Block>,
    /// The number of the section's first page, when it starts anew.
    pub first_page_number: Option<u32>,
}

#[derive(Debug, Clone)]
pub enum Block {
    Paragraph(FlowParagraph),
    Table(FlowTable),
}

#[derive(Debug, Clone, Default)]
pub struct FlowParagraph {
    pub style: ParagraphLook,
    pub style_name: String,
    /// 0 for the first outline level.
    pub outline: Option<u8>,
    pub list: Option<ListMark>,
    pub page_break: bool,
    pub column_break: bool,
    pub inlines: Vec<Inline>,
    /// The look of text typed into the paragraph when it is empty.
    pub look: TextLook,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ListMark {
    pub list: usize,
    pub level: u8,
    /// What the paragraph shows: "1.", "가)" or a bullet.
    pub marker: String,
    /// The paragraph's own number, from 1.
    pub number: u32,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct ListDefinition {
    pub levels: Vec<ListLevel>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ListLevel {
    /// The bullet character; none for a numbered level.
    pub bullet: Option<char>,
    /// HWPX's numFormat: DIGIT, HANGUL_SYLLABLE, CIRCLED_DIGIT, LATIN_SMALL …
    pub format: String,
    /// HWPX's pattern: "^1." shows the first level's number and a full stop.
    pub pattern: String,
    pub start: u32,
}

impl ListLevel {
    pub fn bullet(mark: char) -> Self {
        Self { bullet: Some(mark), format: "DIGIT".into(), pattern: String::new(), start: 1 }
    }

    pub fn number(format: &str, pattern: &str, start: u32) -> Self {
        Self { bullet: None, format: format.into(), pattern: pattern.into(), start }
    }
}

impl ListDefinition {
    /// Level `level`, or the nearest one above it that exists.
    pub fn level(&self, level: u8) -> Option<&ListLevel> {
        self.levels.get(usize::from(level)).or(self.levels.last())
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub enum Align {
    #[default]
    Justify,
    Left,
    Center,
    Right,
    Distribute,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum LineSpacing {
    /// Percent of the font size, as Hangul counts it (160 is a new document's).
    Percent(i32),
    /// The whole line's height.
    Fixed(i32),
    AtLeast(i32),
    /// The room between two lines.
    Between(i32),
}

impl Default for LineSpacing {
    fn default() -> Self {
        Self::Percent(160)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct TabStop {
    pub position: i32,
    /// LEFT, RIGHT, CENTER or DECIMAL.
    pub kind: TabKind,
    pub dotted: bool,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub enum TabKind {
    #[default]
    Left,
    Right,
    Center,
    Decimal,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Hash)]
pub struct ParagraphLook {
    pub align: Align,
    pub left: i32,
    pub right: i32,
    /// The first line's extra indent; negative for a hanging indent (내어쓰기).
    pub indent: i32,
    pub before: i32,
    pub after: i32,
    pub line: LineSpacing,
    pub keep_with_next: bool,
    pub keep_lines: bool,
    pub widow_control: bool,
    pub page_break_before: bool,
    pub tabs: Vec<TabStop>,
    pub borders: [Edge; 4],
    pub fill: Option<u32>,
}

/// A border line. Edges are kept in the order left, right, top, bottom.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub struct Edge {
    pub kind: EdgeKind,
    /// In hundredths of a millimetre.
    pub width: i32,
    pub color: u32,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub enum EdgeKind {
    #[default]
    None,
    Solid,
    Dash,
    Dot,
    Double,
}

impl Edge {
    pub fn solid(width: i32, color: u32) -> Self {
        Self { kind: EdgeKind::Solid, width, color }
    }

    pub fn shown(&self) -> bool {
        self.kind != EdgeKind::None
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub enum Underline {
    #[default]
    None,
    Single,
    Double,
    Dotted,
    Dashed,
    Wave,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct TextLook {
    /// The Hangul font and the Latin one; they differ only when the document says so.
    pub font: String,
    pub latin_font: String,
    pub size: i32,
    pub bold: bool,
    pub italic: bool,
    pub underline: Underline,
    pub underline_color: Option<u32>,
    pub strike: bool,
    pub superscript: bool,
    pub subscript: bool,
    pub color: u32,
    pub shade: Option<u32>,
    /// 자간 in percent of the size, 장평 in percent.
    pub spacing: i32,
    pub ratio: i32,
    /// 글자 위치 in percent of the size, positive downwards.
    pub offset: i32,
    pub outline: bool,
    pub shadow: bool,
    pub emboss: bool,
    pub engrave: bool,
}

impl Default for TextLook {
    fn default() -> Self {
        Self {
            font: "함초롬바탕".into(), latin_font: "함초롬바탕".into(), size: 1000, bold: false, italic: false,
            underline: Underline::None, underline_color: None, strike: false, superscript: false, subscript: false,
            color: 0, shade: None, spacing: 0, ratio: 100, offset: 0, outline: false, shadow: false, emboss: false,
            engrave: false,
        }
    }
}

#[derive(Debug, Clone)]
pub enum Inline {
    Text(String, TextLook),
    Tab(TextLook),
    LineBreak(TextLook),
    Picture(FlowPicture),
    /// Text up to the matching `LinkEnd` leads to this address; `#name` is a bookmark here.
    LinkStart(String),
    LinkEnd,
    Note { end: bool, blocks: Vec<Block>, look: TextLook },
    PageNumber(TextLook),
    PageCount(TextLook),
    Bookmark(String),
    /// A memo on the text up to the `MemoEnd` of its number, which may stand in a later paragraph.
    MemoStart(FlowMemo),
    MemoEnd(u32),
}

#[derive(Debug, Clone, Default)]
pub struct FlowMemo {
    /// Its number in the document, from 1.
    pub id: u32,
    pub author: String,
    /// When it was made, as "2026-12-21T09:30:00Z"; empty when the document does not say.
    pub date: String,
    pub blocks: Vec<Block>,
}

#[derive(Debug, Clone, Default)]
pub struct FlowPicture {
    pub image: usize,
    pub width: i32,
    pub height: i32,
    pub description: String,
    pub link: Option<String>,
    pub place: Option<PicturePlace>,
    /// The part of the picture shown, as fractions cut off left, right, top and bottom, in 1/1000.
    pub crop: [i32; 4],
}

/// Where a picture that does not sit in a line is put.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PicturePlace {
    /// From the column's left edge and the paragraph's top, or from the paper's corner.
    pub x: i32,
    pub y: i32,
    pub from_paper: bool,
    /// Text goes beside it, above and below it, or over or under it.
    pub wrap: Wrap,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Wrap {
    #[default]
    Square,
    TopAndBottom,
    Behind,
    InFront,
}

#[derive(Debug, Clone, Default)]
pub struct FlowTable {
    pub columns: Vec<i32>,
    pub rows: u16,
    pub cells: Vec<FlowCell>,
    pub align: Align,
    pub repeat_header: bool,
    pub caption: Vec<Block>,
    pub caption_above: bool,
    pub page_break: bool,
}

#[derive(Debug, Clone, Default)]
pub struct FlowCell {
    pub row: u16,
    pub column: u16,
    pub row_span: u16,
    pub column_span: u16,
    pub height: i32,
    /// left, right, top, bottom
    pub borders: [Edge; 4],
    pub margins: [i32; 4],
    pub fill: Option<u32>,
    pub vertical: CellAlign,
    pub header: bool,
    pub blocks: Vec<Block>,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum CellAlign {
    #[default]
    Top,
    Center,
    Bottom,
}

impl FlowTable {
    pub fn width(&self) -> i32 {
        self.columns.iter().sum()
    }

    pub fn cell_width(&self, cell: &FlowCell) -> i32 {
        let first = usize::from(cell.column).min(self.columns.len());
        let last = (first + usize::from(cell.column_span.max(1))).min(self.columns.len());
        self.columns[first..last].iter().sum()
    }

    /// The cells that start in `row`, from left to right.
    pub fn row_cells(&self, row: u16) -> Vec<&FlowCell> {
        let mut cells: Vec<&FlowCell> = self.cells.iter().filter(|cell| cell.row == row).collect();
        cells.sort_by_key(|cell| cell.column);
        cells
    }

    /// What lies at each column of `row`: a cell starting there, one that came down from a row
    /// above, or nothing. Spanned columns are skipped.
    pub fn row_slots(&self, row: u16) -> Vec<RowSlot<'_>> {
        let columns = u16::try_from(self.columns.len()).unwrap_or(u16::MAX);
        let mut slots = Vec::new();
        let mut column = 0;
        while column < columns {
            let found = self.cells.iter().find(|cell| {
                (cell.row..cell.row.saturating_add(cell.row_span.max(1))).contains(&row)
                    && (cell.column..cell.column.saturating_add(cell.column_span.max(1))).contains(&column)
            });
            match found {
                Some(cell) => {
                    slots.push(if cell.row == row { RowSlot::Starts(cell) } else { RowSlot::Continues(cell) });
                    column = cell.column.saturating_add(cell.column_span.max(1)).max(column + 1);
                }
                None => {
                    slots.push(RowSlot::Empty(column));
                    column += 1;
                }
            }
        }
        slots
    }

    pub fn row_height(&self, row: u16) -> i32 {
        self.cells.iter().filter(|cell| cell.row == row && cell.row_span <= 1).map(|cell| cell.height).max().unwrap_or(0)
    }

    /// Fills the places no cell covers with empty cells, so every row is whole.
    pub fn fill_gaps(&mut self) {
        let columns = self.columns.len();
        let mut covered = vec![false; columns * usize::from(self.rows)];
        for cell in &self.cells {
            for row in cell.row..cell.row.saturating_add(cell.row_span.max(1)).min(self.rows) {
                for column in usize::from(cell.column)..(usize::from(cell.column) + usize::from(cell.column_span.max(1))).min(columns) {
                    covered[usize::from(row) * columns + column] = true;
                }
            }
        }
        for (index, covered) in covered.into_iter().enumerate() {
            if !covered {
                self.cells.push(FlowCell {
                    row: (index / columns) as u16, column: (index % columns) as u16, row_span: 1, column_span: 1,
                    blocks: vec![Block::Paragraph(FlowParagraph::default())], ..FlowCell::default()
                });
            }
        }
        self.cells.sort_by_key(|cell| (cell.row, cell.column));
    }
}

pub enum RowSlot<'a> {
    Starts(&'a FlowCell),
    Continues(&'a FlowCell),
    Empty(u16),
}

impl FlowParagraph {
    pub fn text(&self) -> String {
        inline_text(&self.inlines)
    }

    pub fn is_empty(&self) -> bool {
        self.inlines.iter().all(|inline| matches!(inline, Inline::Text(text, _) if text.is_empty()))
    }

    /// The largest letter in the paragraph, which its line height follows.
    pub fn size(&self) -> i32 {
        self.inlines.iter().filter_map(|inline| match inline {
            Inline::Text(_, look) | Inline::Tab(look) => Some(look.size),
            _ => None,
        }).max().unwrap_or(self.look.size)
    }
}

pub fn inline_text(inlines: &[Inline]) -> String {
    let mut text = String::new();
    for inline in inlines {
        match inline {
            Inline::Text(part, _) => text.push_str(part),
            Inline::Tab(_) => text.push('\t'),
            Inline::LineBreak(_) => text.push('\n'),
            _ => {}
        }
    }
    text
}

impl Flow {
    pub fn add_image(&mut self, data: Vec<u8>, extension: &str) -> usize {
        if let Some(index) = self.images.iter().position(|image| image.data == data) {
            return index;
        }
        self.images.push(FlowImage { data, extension: extension.to_ascii_lowercase() });
        self.images.len() - 1
    }

    pub fn has_memos(&self) -> bool {
        let mut found = false;
        self.each_paragraph(&mut |paragraph| found |= paragraph.inlines.iter().any(|inline| matches!(inline, Inline::MemoStart(_))));
        found
    }

    /// Ends every memo in the list of blocks it starts in, and drops ends without a start: a file
    /// may begin one in a table cell and end it after the table.
    pub fn settle_memos(&mut self) {
        for section in &mut self.sections {
            for (_, blocks) in section.headers.iter_mut().chain(&mut section.footers) {
                settle_in(blocks);
            }
            settle_in(&mut section.blocks);
        }
    }

    /// Adds `list` or finds the same one.
    pub fn add_list(&mut self, list: ListDefinition) -> usize {
        match self.lists.iter().position(|known| *known == list) {
            Some(index) => index,
            None => {
                self.lists.push(list);
                self.lists.len() - 1
            }
        }
    }

    /// Runs `visit` on every paragraph: body, cells, notes, captions, headers and footers.
    pub fn each_paragraph(&self, visit: &mut impl FnMut(&FlowParagraph)) {
        for section in &self.sections {
            for (_, blocks) in section.headers.iter().chain(&section.footers) {
                each_in(blocks, visit);
            }
            each_in(&section.blocks, visit);
        }
    }
}

fn each_in(blocks: &[Block], visit: &mut impl FnMut(&FlowParagraph)) {
    for block in blocks {
        match block {
            Block::Paragraph(paragraph) => {
                visit(paragraph);
                for inline in &paragraph.inlines {
                    if let Inline::Note { blocks, .. } | Inline::MemoStart(FlowMemo { blocks, .. }) = inline {
                        each_in(blocks, visit);
                    }
                }
            }
            Block::Table(table) => {
                each_in(&table.caption, visit);
                for cell in &table.cells {
                    each_in(&cell.blocks, visit);
                }
            }
        }
    }
}

fn settle_in(blocks: &mut [Block]) {
    let mut open: Vec<u32> = Vec::new();
    for block in blocks.iter_mut() {
        match block {
            Block::Paragraph(paragraph) => {
                paragraph.inlines.retain(|inline| match inline {
                    Inline::MemoStart(memo) => {
                        open.push(memo.id);
                        true
                    }
                    Inline::MemoEnd(id) => {
                        let known = open.iter().position(|open| open == id);
                        if let Some(at) = known {
                            open.remove(at);
                        }
                        known.is_some()
                    }
                    _ => true,
                });
                for inline in &mut paragraph.inlines {
                    if let Inline::Note { blocks, .. } = inline {
                        settle_in(blocks);
                    }
                }
            }
            Block::Table(table) => {
                settle_in(&mut table.caption);
                for cell in &mut table.cells {
                    settle_in(&mut cell.blocks);
                }
            }
        }
    }
    if open.is_empty() {
        return;
    }
    for block in blocks {
        let Block::Paragraph(paragraph) = block else { continue };
        let mut at = 0;
        while at < paragraph.inlines.len() {
            let unended = match &paragraph.inlines[at] {
                Inline::MemoStart(memo) if open.contains(&memo.id) => Some(memo.id),
                _ => None,
            };
            at += 1;
            if let Some(id) = unended {
                paragraph.inlines.insert(at, Inline::MemoEnd(id));
                at += 1;
            }
        }
    }
}

/// `number` written in HWPX's number format `format`.
pub fn number_text(format: &str, number: u32) -> String {
    let nth = |letters: &str| {
        let letters: Vec<char> = letters.chars().collect();
        let index = number.saturating_sub(1) as usize;
        letters[index % letters.len()].to_string().repeat(index / letters.len() + 1)
    };
    let circled = |first: u32, count: u32| {
        if (1..=count).contains(&number) { char::from_u32(first + number - 1).map(String::from) } else { None }
            .unwrap_or_else(|| format!("({number})"))
    };
    match format {
        "CIRCLED_DIGIT" => if (21..=35).contains(&number) {
            char::from_u32(0x3251 + number - 21).map_or_else(String::new, String::from)
        } else {
            circled(0x2460, 20)
        },
        "ROMAN_CAPITAL" => roman(number),
        "ROMAN_SMALL" => roman(number).to_lowercase(),
        "LATIN_CAPITAL" => nth("ABCDEFGHIJKLMNOPQRSTUVWXYZ"),
        "LATIN_SMALL" => nth("abcdefghijklmnopqrstuvwxyz"),
        "CIRCLED_LATIN_CAPITAL" => circled(0x24B6, 26),
        "CIRCLED_LATIN_SMALL" => circled(0x24D0, 26),
        "HANGUL_SYLLABLE" => nth("가나다라마바사아자차카타파하"),
        "CIRCLED_HANGUL_SYLLABLE" => circled(0x326E, 14),
        "HANGUL_JAMO" => nth("ㄱㄴㄷㄹㅁㅂㅅㅇㅈㅊㅋㅌㅍㅎ"),
        "CIRCLED_HANGUL_JAMO" => circled(0x3260, 14),
        "HANGUL_PHONETIC" => spoken(number, &["일", "이", "삼", "사", "오", "육", "칠", "팔", "구"], &["", "십", "백", "천"]),
        "IDEOGRAPH" => spoken(number, &["一", "二", "三", "四", "五", "六", "七", "八", "九"], &["", "十", "百", "千"]),
        "CIRCLED_IDEOGRAPH" => circled(0x3280, 10),
        "DECAGON_CIRCLE" => nth("갑을병정무기경신임계"),
        "DECAGON_CIRCLE_HANJA" => nth("甲乙丙丁戊己庚辛壬癸"),
        _ => number.to_string(),
    }
}

fn roman(mut number: u32) -> String {
    let mut text = String::new();
    for (value, letters) in [
        (1000, "M"), (900, "CM"), (500, "D"), (400, "CD"), (100, "C"), (90, "XC"), (50, "L"), (40, "XL"), (10, "X"),
        (9, "IX"), (5, "V"), (4, "IV"), (1, "I"),
    ] {
        while number >= value && text.len() < 64 {
            text.push_str(letters);
            number -= value;
        }
    }
    text
}

fn spoken(number: u32, digits: &[&str; 9], places: &[&str; 4]) -> String {
    if number == 0 || number > 9999 {
        return number.to_string();
    }
    let mut text = String::new();
    for place in (0..4).rev() {
        let digit = number / 10u32.pow(place) % 10;
        if digit > 0 {
            if digit > 1 || place == 0 {
                text.push_str(digits[digit as usize - 1]);
            }
            text.push_str(places[place as usize]);
        }
    }
    text
}

/// Counts list paragraphs and makes their markers.
#[derive(Default)]
pub struct ListCounter {
    numbers: std::collections::HashMap<usize, Vec<u32>>,
}

impl ListCounter {
    /// The marker and number of the next paragraph at `level` of list `index`.
    pub fn next(&mut self, index: usize, list: &ListDefinition, level: u8) -> (String, u32) {
        let Some(definition) = list.level(level) else { return (String::new(), 1) };
        if let Some(mark) = definition.bullet {
            return (mark.to_string(), 1);
        }
        let numbers = self.numbers.entry(index).or_default();
        let depth = usize::from(level);
        while numbers.len() <= depth {
            // A level used before its parents counts them as being at their start.
            let start = list.level(numbers.len() as u8).map_or(1, |level| level.start);
            numbers.push(if numbers.len() == depth { start.saturating_sub(1) } else { start });
        }
        numbers.truncate(depth + 1);
        numbers[depth] = numbers[depth].saturating_add(1);
        (marker(list, definition, numbers), numbers[depth])
    }

    pub fn restart(&mut self, index: usize, level: u8, start: u32) {
        let numbers = self.numbers.entry(index).or_default();
        let depth = usize::from(level);
        while numbers.len() <= depth {
            numbers.push(1);
        }
        numbers.truncate(depth + 1);
        numbers[depth] = start.saturating_sub(1);
    }
}

fn marker(list: &ListDefinition, level: &ListLevel, numbers: &[u32]) -> String {
    let mut text = String::new();
    let mut letters = level.pattern.chars().peekable();
    while let Some(letter) = letters.next() {
        if letter != '^' {
            text.push(letter);
            continue;
        }
        match letters.peek().copied() {
            Some(digit) if digit.is_ascii_digit() || digit == ':' => {
                letters.next();
                let place = if digit == ':' { 9 } else { (digit as usize - '0' as usize).saturating_sub(1) };
                let format = list.level(place as u8).map_or("DIGIT", |level| level.format.as_str());
                text.push_str(&number_text(format, numbers.get(place).copied().unwrap_or(1)));
            }
            Some('n' | 'N') => {
                letters.next();
                text.push_str(&numbers.iter().map(u32::to_string).collect::<Vec<_>>().join("."));
            }
            _ => text.push('^'),
        }
    }
    text
}

/// "#RRGGBB" for a style sheet.
pub fn css_color(color: u32) -> String {
    format!("#{:06x}", color & 0xFF_FFFF)
}

pub fn hex_color(color: u32) -> String {
    format!("{:06X}", color & 0xFF_FFFF)
}

/// "#RGB", "#RRGGBB", "RRGGBB" or "#AARRGGBB".
pub fn parse_hex_color(text: &str) -> Option<u32> {
    let digits = text.trim().trim_start_matches('#');
    if !digits.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return None;
    }
    match digits.len() {
        3 => {
            let value = u32::from_str_radix(digits, 16).ok()?;
            Some(((value >> 8 & 15) * 0x11_0000) | ((value >> 4 & 15) * 0x1100) | ((value & 15) * 0x11))
        }
        6 | 8 => u32::from_str_radix(digits, 16).ok().map(|value| value & 0xFF_FFFF),
        _ => None,
    }
}

/// Text made safe for XML and HTML, quotes included; characters XML cannot hold are dropped.
pub fn escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len() + 16);
    for letter in text.chars() {
        match letter {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\t' | '\n' | '\r' => out.push(letter),
            letter if letter < ' ' || matches!(letter, '\u{FFFE}' | '\u{FFFF}') => {}
            letter => out.push(letter),
        }
    }
    out
}

/// What a picture file is, from its first bytes.
pub fn image_extension(data: &[u8]) -> Option<&'static str> {
    Some(match data {
        [0x89, b'P', b'N', b'G', ..] => "png",
        [0xFF, 0xD8, 0xFF, ..] => "jpg",
        [b'G', b'I', b'F', b'8', ..] => "gif",
        [b'B', b'M', ..] => "bmp",
        [b'I', b'I', 42, 0, ..] | [b'M', b'M', 0, 42, ..] => "tif",
        [0xD7, 0xCD, 0xC6, 0x9A, ..] | [1, 0, 9, 0, ..] => "wmf",
        [1, 0, 0, 0, ..] if data.get(40..44) == Some(&b" EMF"[..]) => "emf",
        [b'R', b'I', b'F', b'F', _, _, _, _, b'W', b'E', b'B', b'P', ..] => "webp",
        _ => return None,
    })
}

/// The picture's size in pixels, from its header.
pub fn image_size(data: &[u8]) -> Option<(u32, u32)> {
    let big = |at: usize| Some(u32::from_be_bytes(data.get(at..at + 4)?.try_into().ok()?));
    let little = |at: usize| Some(u32::from_le_bytes(data.get(at..at + 4)?.try_into().ok()?));
    let short = |at: usize| Some(u32::from(u16::from_le_bytes(data.get(at..at + 2)?.try_into().ok()?)));
    match image_extension(data)? {
        "png" => Some((big(16)?, big(20)?)),
        "gif" => Some((short(6)?, short(8)?)),
        "bmp" => Some((little(18)?, (little(22)? as i32).unsigned_abs())),
        "jpg" => {
            let mut at = 2;
            while at + 9 < data.len() {
                if data[at] != 0xFF {
                    at += 1;
                    continue;
                }
                let kind = data[at + 1];
                if matches!(kind, 0xC0..=0xCF) && !matches!(kind, 0xC4 | 0xC8 | 0xCC) {
                    let size = |at: usize| u32::from(u16::from_be_bytes([data[at], data[at + 1]]));
                    return Some((size(at + 7), size(at + 5)));
                }
                if kind == 0xFF || kind == 1 || (0xD0..=0xD9).contains(&kind) {
                    at += if kind == 0xFF { 1 } else { 2 };
                    continue;
                }
                at += 2 + usize::from(u16::from_be_bytes([data[at + 2], data[at + 3]]));
            }
            None
        }
        "tif" => {
            let big_endian = data[0] == b'M';
            let word = |at: usize| {
                let bytes: [u8; 2] = data.get(at..at + 2)?.try_into().ok()?;
                Some(u32::from(if big_endian { u16::from_be_bytes(bytes) } else { u16::from_le_bytes(bytes) }))
            };
            let long = |at: usize| if big_endian { big(at) } else { little(at) };
            let directory = long(4)? as usize;
            let mut size = (None, None);
            for index in 0..word(directory)? as usize {
                let entry = directory + 2 + index * 12;
                let value = if word(entry + 2)? == 3 { word(entry + 8)? } else { long(entry + 8)? };
                match word(entry)? {
                    256 => size.0 = Some(value),
                    257 => size.1 = Some(value),
                    _ => {}
                }
            }
            Some((size.0?, size.1?))
        }
        "emf" => {
            let frame = |at: usize| little(at).map(|value| value as i32);
            // The frame is in hundredths of a millimetre; shown at 96 dpi.
            let pixels = |length: i32| (f64::from(length) / 2540.0 * 96.0).round().max(1.0) as u32;
            Some((pixels(frame(32)? - frame(24)?), pixels(frame(36)? - frame(28)?)))
        }
        _ => None,
    }
}

/// Fits a picture of `pixels` at 96 dpi into `limit` HWPUNIT across, keeping its shape.
pub fn natural_size(pixels: (u32, u32), limit: i32) -> (i32, i32) {
    let (width, height) = (f64::from(pixels.0.max(1)) * 75.0, f64::from(pixels.1.max(1)) * 75.0);
    let scale = (f64::from(limit) / width).min(1.0);
    ((width * scale) as i32, (height * scale) as i32)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_memo_ends_where_its_blocks_do() {
        let memo = |id| Inline::MemoStart(FlowMemo { id, ..FlowMemo::default() });
        let paragraph = |inlines| Block::Paragraph(FlowParagraph { inlines, ..FlowParagraph::default() });
        let text = || Inline::Text("글".into(), TextLook::default());
        let cell = FlowCell { blocks: vec![paragraph(vec![memo(1), text()])], ..FlowCell::default() };
        let table = FlowTable { columns: vec![1000], rows: 1, cells: vec![cell], ..FlowTable::default() };
        let blocks = vec![Block::Table(table), paragraph(vec![text(), Inline::MemoEnd(1), memo(2)]), paragraph(vec![text(), Inline::MemoEnd(2)])];
        let mut flow = Flow { sections: vec![FlowSection { blocks, ..FlowSection::default() }], ..Flow::default() };
        assert!(flow.has_memos());
        flow.settle_memos();
        let mut kinds = Vec::new();
        flow.each_paragraph(&mut |paragraph| kinds.push(paragraph.inlines.iter().map(|inline| match inline {
            Inline::MemoStart(memo) => format!("<{}", memo.id),
            Inline::MemoEnd(id) => format!("{id}>"),
            _ => "t".into(),
        }).collect::<String>()));
        assert_eq!(kinds, ["<11>t", "t<2", "t2>"]);
    }
}
