//! Rich text (RTF) read into a [`Flow`].
use std::collections::HashMap;

use super::codepage;
use super::docx_read::{Field, field_kind, hanging};
use super::flow::*;
use super::hwpx_read::{LOST_OLE, LOST_SHAPES, push_text, readable_bullet, solve_columns};
use super::rtf_write::format_of_kind;

#[derive(Clone, Copy, PartialEq, Debug)]
enum Place {
    Body,
    Skip,
    /// What describes a drawing object, whose picture counts and whose words do not.
    Shape,
    Fonts,
    Colors,
    Title,
    Instruction,
    Picture,
    ListText,
    LevelText,
    LevelNumbers,
    Bookmark,
}

#[derive(Clone)]
struct State {
    place: Place,
    letters: TextLook,
    paragraph: ParagraphLook,
    outline: Option<u8>,
    list: Option<(i32, u8)>,
    page: u32,
    /// How many characters follow a \u for readers without Unicode.
    after_unicode: usize,
    nest: usize,
    edge: Option<usize>,
    border_of_cell: bool,
    /// Which of the font table's faces this run's letters take: Hangul's or the others.
    double_byte: Option<bool>,
}

/// A row being described, and the cells read for it.
#[derive(Clone, Default)]
pub struct Row {
    pub ends: Vec<CellSetup>,
    current: CellSetup,
    pub left: i32,
    pub height: i32,
    pub header: bool,
    pub align: Align,
}

#[derive(Clone, Default)]
pub struct CellSetup {
    pub end: i32,
    pub borders: [Edge; 4],
    pub margins: [Option<i32>; 4],
    pub fill: Option<u32>,
    pub vertical: CellAlign,
    pub merge_first: bool,
    pub merge_next: bool,
    pub across_first: bool,
    pub across_next: bool,
}

/// What is being gathered at one depth of tables.
#[derive(Default)]
struct Level {
    blocks: Vec<Block>,
    cells: Vec<Vec<Block>>,
    rows: Vec<(Row, Vec<Vec<Block>>)>,
}

#[derive(Default)]
struct Gathered {
    levels: Vec<Level>,
    inlines: Vec<Inline>,
    mark: String,
}

struct Reader {
    flow: Flow,
    section: FlowSection,
    state: State,
    stack: Vec<(State, Option<Ended>)>,
    fonts: HashMap<i32, (String, u32)>,
    font: i32,
    colors: Vec<Option<u32>>,
    page: u32,
    areas: Vec<Gathered>,
    row: Row,
    text: String,
    pending: Vec<u8>,
    skip: usize,
    picture: PictureSetup,
    shape: Option<ShapeSetup>,
    /// Whether the last drawing object was a picture that has been read.
    shape_read: bool,
    instructions: Vec<String>,
    definitions: HashMap<i32, usize>,
    overrides: HashMap<i32, i32>,
    list: ListDefinition,
    list_id: i32,
    level: (i32, u32, String),
    ls: i32,
    counter: ListCounter,
    page_break: bool,
}

#[derive(Default, Clone)]
struct PictureSetup {
    kind: &'static str,
    width: i32,
    height: i32,
    scale: (i32, i32),
    digits: Vec<u8>,
    half: Option<u8>,
}

/// Where a drawing object stands.
#[derive(Default, Clone, Copy)]
struct ShapeSetup {
    left: i32,
    top: i32,
    right: i32,
    bottom: i32,
    from_page: (bool, bool),
    wrap: i32,
    behind: bool,
    read: bool,
}

/// What closing a group completes.
#[derive(Clone, PartialEq)]
enum Ended {
    Field(bool),
    Instruction,
    Picture,
    Shape,
    Header(bool, PageKind),
    Note(bool),
    ListText,
    Bookmark,
    Level,
    LevelText,
    List,
    Override,
    Title,
    Font,
}

pub fn is_rtf(bytes: &[u8]) -> bool {
    bytes.starts_with(b"{\\rtf")
}

pub fn read(bytes: &[u8]) -> Option<Flow> {
    if !is_rtf(bytes) {
        return None;
    }
    let letters = TextLook { font: "맑은 고딕".into(), latin_font: "맑은 고딕".into(), size: 1200, ..TextLook::default() };
    let state = State {
        place: Place::Body, letters, paragraph: plain_paragraph(), outline: None, list: None, page: 949, after_unicode: 1, nest: 0, edge: None,
        border_of_cell: false, double_byte: None,
    };
    let page = PageSetup { width: 61_200, height: 79_200, left: 9000, right: 9000, top: 7200, bottom: 7200, header: 3600, footer: 3600, ..PageSetup::default() };
    let mut reader = Reader {
        flow: Flow::default(), section: FlowSection { page, ..FlowSection::default() }, state, stack: Vec::new(), fonts: HashMap::new(), font: 0,
        colors: Vec::new(), page: 1252, areas: vec![Gathered::default()], row: Row::default(), text: String::new(), pending: Vec::new(), skip: 0,
        picture: PictureSetup::default(), shape: None, shape_read: false, instructions: Vec::new(), definitions: HashMap::new(), overrides: HashMap::new(),
        list: ListDefinition::default(), list_id: 0, level: (0, 1, String::new()), ls: 0, counter: ListCounter::default(), page_break: false,
    };
    reader.run(bytes);
    reader.flush();
    reader.end_paragraph_if_open();
    reader.end_section();
    Some(reader.flow)
}

fn plain_paragraph() -> ParagraphLook {
    ParagraphLook { align: Align::Left, line: LineSpacing::Percent(120), ..ParagraphLook::default() }
}

impl Reader {
    fn run(&mut self, bytes: &[u8]) {
        let mut at = 0;
        while at < bytes.len() {
            match bytes[at] {
                b'{' => {
                    self.flush();
                    self.skip = 0;
                    if self.stack.len() > 2000 {
                        return;
                    }
                    self.stack.push((self.state.clone(), None));
                    at += 1;
                }
                b'}' => {
                    self.flush();
                    self.skip = 0;
                    if let Some((state, ended)) = self.stack.pop() {
                        if let Some(ended) = ended {
                            self.end(ended);
                        }
                        self.state = state;
                    }
                    at += 1;
                }
                b'\\' => at = self.control(bytes, at + 1),
                b'\r' | b'\n' => at += 1,
                byte => {
                    self.byte(byte);
                    at += 1;
                }
            }
        }
    }

    fn byte(&mut self, byte: u8) {
        if self.skip > 0 {
            self.skip -= 1;
            return;
        }
        if self.state.place == Place::Picture {
            let Some(digit) = (byte as char).to_digit(16) else { return };
            match self.picture.half.take() {
                Some(high) => self.picture.digits.push(high << 4 | digit as u8),
                None => self.picture.half = Some(digit as u8),
            }
            return;
        }
        self.pending.push(byte);
    }

    /// Turns the bytes gathered so far into text in the run's code page.
    fn flush(&mut self) {
        if !self.pending.is_empty() {
            let bytes = std::mem::take(&mut self.pending);
            let text = if self.state.place == Place::LevelText || self.state.place == Place::LevelNumbers {
                bytes.iter().map(|byte| char::from(*byte)).collect()
            } else {
                codepage::decode_loose(self.state.page, &bytes)
            };
            self.add(&text);
        }
    }

    fn add(&mut self, text: &str) {
        match self.state.place {
            Place::Skip | Place::Picture | Place::Shape => {}
            Place::Body => {
                let look = self.look();
                if let Some(area) = self.areas.last_mut() {
                    push_text(&mut area.inlines, text, look);
                }
            }
            Place::ListText => {
                if let Some(area) = self.areas.last_mut() {
                    area.mark.push_str(text);
                }
            }
            Place::Instruction => {
                if let Some(instruction) = self.instructions.last_mut() {
                    instruction.push_str(text);
                }
            }
            Place::LevelText => self.level.2.push_str(text),
            Place::LevelNumbers => {}
            Place::Colors => {
                for _ in text.matches(';') {
                    let color = self.text_color();
                    self.colors.push(color);
                    self.text.clear();
                }
            }
            Place::Fonts | Place::Title | Place::Bookmark => self.text.push_str(text),
        }
    }

    /// The colour described since the last `;`: "r,g,b" gathered in `text`.
    fn text_color(&self) -> Option<u32> {
        let mut color = None;
        for part in self.text.split(',').filter(|part| !part.is_empty()) {
            let (name, value) = part.split_at(1);
            let value: u32 = value.parse().ok()?;
            let shift = match name { "r" => 16, "g" => 8, _ => 0 };
            color = Some(color.unwrap_or(0) | value.min(255) << shift);
        }
        color
    }

    fn look(&self) -> TextLook {
        let mut look = self.state.letters.clone();
        look.size = look.size.max(100);
        look
    }

    fn inline(&mut self, make: impl FnOnce(TextLook) -> Inline) {
        self.flush();
        if self.state.place == Place::Body {
            let look = self.look();
            if let Some(area) = self.areas.last_mut() {
                area.inlines.push(make(look));
            }
        }
    }

    fn control(&mut self, bytes: &[u8], at: usize) -> usize {
        let Some(first) = bytes.get(at).copied() else { return at };
        if !first.is_ascii_alphabetic() {
            match first {
                b'\'' => {
                    let digits = bytes.get(at + 1..at + 3).and_then(|digits| std::str::from_utf8(digits).ok());
                    if let Some(byte) = digits.and_then(|digits| u8::from_str_radix(digits, 16).ok()) {
                        if self.skip > 0 {
                            self.skip -= 1;
                            return at + 3;
                        }
                        self.pending.push(byte);
                    }
                    return at + 3;
                }
                b'\\' | b'{' | b'}' => self.byte(first),
                b'~' => { self.flush(); self.add("\u{A0}"); }
                b'-' => { self.flush(); self.add("\u{AD}"); }
                b'_' => { self.flush(); self.add("\u{2011}"); }
                b'*' => {
                    // What follows may be passed over by a reader that does not know it.
                    self.flush();
                    let name: String = bytes[at + 1..].iter().skip_while(|byte| matches!(byte, b' ' | b'\r' | b'\n')).skip(1)
                        .take_while(|byte| byte.is_ascii_alphabetic()).map(|byte| char::from(*byte)).collect();
                    let known = ["fldinst", "bkmkstart", "listtable", "listoverridetable", "shppict", "nesttableprops", "pn", "cs", "shpinst"];
                    if name == "annotation" {
                        self.flow.losses.insert("메모");
                    }
                    if !known.contains(&name.as_str()) {
                        self.state.place = Place::Skip;
                    }
                }
                b'\n' | b'\r' => self.word("par", None),
                _ => {}
            }
            return at + 1;
        }
        let end = bytes[at..].iter().position(|byte| !byte.is_ascii_alphabetic()).map_or(bytes.len(), |length| at + length);
        let name = std::str::from_utf8(&bytes[at..end]).unwrap_or_default();
        let mut next = end;
        if bytes.get(next) == Some(&b'-') {
            next += 1;
        }
        while bytes.get(next).is_some_and(u8::is_ascii_digit) && next - end < 12 {
            next += 1;
        }
        let number = std::str::from_utf8(&bytes[end..next]).ok().and_then(|digits| digits.parse::<i32>().ok());
        if bytes.get(next) == Some(&b' ') {
            next += 1;
        }
        if name == "bin" {
            let count = number.unwrap_or(0).max(0) as usize;
            let data = &bytes[next.min(bytes.len())..(next + count).min(bytes.len())];
            if self.state.place == Place::Picture {
                self.picture.digits.extend_from_slice(data);
            }
            return next + count;
        }
        if self.skip > 0 && name != "u" {
            self.skip -= 1;
            return next;
        }
        if name == "u" {
            self.flush();
            self.skip = self.state.after_unicode;
            self.unit(number.unwrap_or(0) as u16);
            return next;
        }
        self.word(name, number);
        next
    }

    /// One UTF-16 unit; two of them make one character past the first plane.
    fn unit(&mut self, unit: u16) {
        if (0xD800..0xDC00).contains(&unit) {
            self.level.1 = u32::from(unit);
            return;
        }
        let letter = if (0xDC00..0xE000).contains(&unit) {
            char::decode_utf16([self.level.1 as u16, unit]).next().and_then(Result::ok)
        } else {
            char::from_u32(u32::from(unit))
        };
        if let Some(letter) = letter {
            let letter = if ('\u{F020}'..='\u{F0FF}').contains(&letter) { readable_bullet(letter) } else { letter };
            self.add(letter.encode_utf8(&mut [0; 4]));
        }
    }

    fn mark_end(&mut self, ended: Ended) {
        if let Some((_, end)) = self.stack.last_mut() {
            *end = Some(ended);
        }
    }

    fn word(&mut self, name: &str, number: Option<i32>) {
        let value = number.unwrap_or(0);
        let on = number != Some(0);
        self.flush();
        if self.state.place == Place::Skip {
            return;
        }
        let hwp = value.saturating_mul(5);
        match name {
            // ---- the file ----
            "ansicpg" => (self.page, self.state.page) = (value.max(0) as u32, value.max(0) as u32),
            "uc" => self.state.after_unicode = value.clamp(0, 10) as usize,
            "fonttbl" => { self.state.place = Place::Fonts; self.text.clear(); }
            "colortbl" => { self.state.place = Place::Colors; self.text.clear(); }
            "red" | "green" | "blue" if self.state.place == Place::Colors => self.text.push_str(&format!("{}{value},", &name[..1])),
            "title" => { self.state.place = Place::Title; self.text.clear(); self.mark_end(Ended::Title); }
            "stylesheet" | "generator" | "operator" | "author" | "creatim" | "revtim" | "printim" | "company" | "subject" | "keywords" | "doccomm"
            | "themedata" | "datastore" | "latentstyles" | "rsidtbl" | "xmlnstbl" | "pgptbl" | "filetbl" | "revtbl" | "nonesttables" | "nonshppict"
            | "comment" | "category" | "manager" | "hlinkbase" | "objdata" | "datafield" | "falt" | "panose" | "fontemb" | "fname" | "ftnsep" | "ftnsepc"
            | "ftncn" | "aftnsep" | "aftnsepc" | "aftncn" | "tc" | "xe" | "bkmkend" | "pntxta" | "pntxtb" => self.state.place = Place::Skip,
            "shpinst" => {
                self.shape = Some(ShapeSetup::default());
                self.state.place = Place::Shape;
                self.mark_end(Ended::Shape);
            }
            "shptxt" => { self.flow.losses.insert(LOST_SHAPES); self.state.place = Place::Skip; }
            // What older programs show in its place: the same picture again.
            "shprslt" if self.shape_read => self.state.place = Place::Skip,
            "shpleft" | "shptop" | "shpright" | "shpbottom" | "shpbxpage" | "shpbypage" | "shpwr" | "shpfblwtxt" => {
                if let Some(shape) = &mut self.shape {
                    match name {
                        "shpleft" => shape.left = hwp,
                        "shptop" => shape.top = hwp,
                        "shpright" => shape.right = hwp,
                        "shpbottom" => shape.bottom = hwp,
                        "shpbxpage" => shape.from_page.0 = true,
                        "shpbypage" => shape.from_page.1 = true,
                        "shpwr" => shape.wrap = value,
                        _ => shape.behind = value != 0,
                    }
                }
            }
            "do" => { self.flow.losses.insert(LOST_SHAPES); self.state.place = Place::Skip; }
            "object" => { self.flow.losses.insert(LOST_OLE); }
            "f" if self.state.place == Place::Fonts => {
                self.font = value;
                self.text.clear();
                self.fonts.insert(value, (String::new(), self.page));
                self.mark_end(Ended::Font);
            }
            "fcharset" if self.state.place == Place::Fonts => {
                let page = match value {
                    129 | 130 => 949, 128 => 932, 134 => 936, 136 => 950, 238 => 1250, 204 => 1251, 161 => 1253, 162 => 1254, _ => self.page,
                };
                if let Some(font) = self.fonts.get_mut(&self.font) { font.1 = page; }
                self.state.page = page;
            }
            // ---- lists ----
            "listtable" | "listoverridetable" => self.state.place = Place::Title,
            "list" => { self.list = ListDefinition::default(); self.mark_end(Ended::List); }
            "listlevel" => { self.level = (0, 1, String::new()); self.mark_end(Ended::Level); }
            "levelnfc" | "levelnfcn" => self.level.0 = value,
            "levelstartat" => self.level.1 = value.max(0) as u32,
            "leveltext" => { self.state.place = Place::LevelText; self.level.2.clear(); self.mark_end(Ended::LevelText); }
            "levelnumbers" => self.state.place = Place::LevelNumbers,
            "listname" => self.state.place = Place::Skip,
            "listoverride" => self.mark_end(Ended::Override),
            "listid" => self.list_id = value,
            "ls" if self.state.place == Place::Title => self.ls = value,
            "ls" => self.state.list = (value > 0).then(|| (value, self.state.list.map_or(0, |(_, level)| level))),
            "ilvl" => self.state.list = Some((self.state.list.map_or(0, |(list, _)| list), value.clamp(0, 8) as u8)),
            "listtext" | "pntext" => {
                self.state.place = Place::ListText;
                if let Some(area) = self.areas.last_mut() { area.mark.clear(); }
                self.mark_end(Ended::ListText);
            }
            "pn" => self.state.place = Place::Skip,
            // ---- pages ----
            "paperw" | "pgwsxn" => self.section.page.width = hwp.max(7200),
            "paperh" | "pghsxn" => self.section.page.height = hwp.max(7200),
            "margl" | "marglsxn" => self.section.page.left = hwp.max(0),
            "margr" | "margrsxn" => self.section.page.right = hwp.max(0),
            "margt" | "margtsxn" => self.section.page.top = hwp.abs(),
            "margb" | "margbsxn" => self.section.page.bottom = hwp.abs(),
            "headery" => self.section.page.header = hwp.max(0),
            "footery" => self.section.page.footer = hwp.max(0),
            "cols" => self.section.page.columns = value.clamp(1, 45) as u16,
            "colsx" => self.section.page.column_gap = hwp.max(0),
            "pgnstarts" | "pgnstart" => self.section.first_page_number = Some(value.max(1) as u32),
            "sect" => { self.end_paragraph(); self.end_section(); }
            "header" | "headerr" | "headerl" | "footer" | "footerr" | "footerl" => {
                let kind = if name.ends_with("rr") || name == "footerr" { PageKind::Odd } else if name.ends_with('l') { PageKind::Even } else { PageKind::Both };
                self.open_area(Ended::Header(name.starts_with("header"), kind));
            }
            "headerf" | "footerf" => self.state.place = Place::Skip,
            "footnote" => self.open_area(Ended::Note(false)),
            "ftnalt" => {
                if let Some((_, Some(Ended::Note(end)))) = self.stack.last_mut() { *end = true; }
            }
            "chftn" => {}
            "page" => { self.end_paragraph_if_open(); self.page_break = true; }
            "column" => self.end_paragraph_if_open(),
            // ---- fields, pictures, marks ----
            "field" => { self.instructions.push(String::new()); self.mark_end(Ended::Field(false)); }
            "fldinst" => { self.state.place = Place::Instruction; self.mark_end(Ended::Instruction); }
            "fldrslt" => self.field_result(),
            "chpgn" => self.inline(Inline::PageNumber),
            "bkmkstart" => { self.state.place = Place::Bookmark; self.text.clear(); self.mark_end(Ended::Bookmark); }
            "pict" => {
                self.picture = PictureSetup { scale: (100, 100), ..PictureSetup::default() };
                self.state.place = Place::Picture;
                self.mark_end(Ended::Picture);
            }
            "pngblip" => self.picture.kind = "png",
            "jpegblip" => self.picture.kind = "jpg",
            "emfblip" => self.picture.kind = "emf",
            "wmetafile" => self.picture.kind = "wmf",
            "dibitmap" | "wbitmap" => self.picture.kind = "dib",
            "picwgoal" => self.picture.width = hwp,
            "pichgoal" => self.picture.height = hwp,
            "picscalex" => self.picture.scale.0 = value,
            "picscaley" => self.picture.scale.1 = value,
            // ---- characters ----
            "par" => self.end_paragraph(),
            "line" | "lbr" => self.inline(Inline::LineBreak),
            "tab" => {
                if self.state.place == Place::Body { self.inline(Inline::Tab); } else { self.add(" "); }
            }
            "emdash" => self.add("—"), "endash" => self.add("–"), "bullet" => self.add("•"), "lquote" => self.add("‘"), "rquote" => self.add("’"),
            "ldblquote" => self.add("“"), "rdblquote" => self.add("”"), "emspace" => self.add("\u{2003}"), "enspace" => self.add("\u{2002}"),
            "plain" => {
                let (font, latin) = self.fonts.get(&0).map(|(name, _)| (name.clone(), name.clone())).filter(|(name, _)| !name.is_empty())
                    .unwrap_or_else(|| (self.state.letters.font.clone(), self.state.letters.latin_font.clone()));
                self.state.letters = TextLook { font, latin_font: latin, size: 1200, ..TextLook::default() };
                self.state.double_byte = None;
            }
            "loch" | "hich" => self.state.double_byte = Some(false),
            "dbch" => self.state.double_byte = Some(true),
            "f" | "af" => {
                if let Some((name, page)) = self.fonts.get(&value).cloned() {
                    if name.is_empty() { return; }
                    let letters = &mut self.state.letters;
                    match self.state.double_byte {
                        Some(true) => letters.font = name,
                        Some(false) => letters.latin_font = name,
                        None => {
                            letters.latin_font.clone_from(&name);
                            // A Western font has no Hangul: those letters keep their own.
                            if page == 949 || self.fonts.values().all(|(_, page)| *page != 949) { letters.font = name; }
                        }
                    }
                    self.state.page = page;
                }
            }
            "fs" => self.state.letters.size = (value * 50).clamp(100, 163_800),
            "b" => self.state.letters.bold = on,
            "i" => self.state.letters.italic = on,
            "strike" | "striked" => self.state.letters.strike = on,
            "outl" => self.state.letters.outline = on,
            "shad" => self.state.letters.shadow = on,
            "embo" => self.state.letters.emboss = on,
            "impr" => self.state.letters.engrave = on,
            "super" => (self.state.letters.superscript, self.state.letters.subscript) = (on, false),
            "sub" => (self.state.letters.subscript, self.state.letters.superscript) = (on, false),
            "nosupersub" => (self.state.letters.superscript, self.state.letters.subscript) = (false, false),
            "ul" | "ulw" => self.state.letters.underline = if on { Underline::Single } else { Underline::None },
            "uldb" => self.state.letters.underline = if on { Underline::Double } else { Underline::None },
            "uld" => self.state.letters.underline = if on { Underline::Dotted } else { Underline::None },
            "uldash" | "uldashd" | "uldashdd" | "ulldash" => self.state.letters.underline = if on { Underline::Dashed } else { Underline::None },
            "ulwave" | "ulhwave" => self.state.letters.underline = if on { Underline::Wave } else { Underline::None },
            "ulnone" => self.state.letters.underline = Underline::None,
            "ulc" => self.state.letters.underline_color = self.color(value),
            "cf" => self.state.letters.color = self.color(value).unwrap_or(0),
            "chcbpat" | "highlight" | "cb" => self.state.letters.shade = self.color(value),
            "expndtw" => self.state.letters.spacing = (hwp * 100 / self.state.letters.size.max(1)).clamp(-50, 50),
            "charscalex" => self.state.letters.ratio = value.clamp(50, 200),
            "dn" => self.state.letters.offset = (number.unwrap_or(6) * 5000 / self.state.letters.size.max(1)).clamp(0, 100),
            "up" => self.state.letters.offset = (number.unwrap_or(6) * -5000 / self.state.letters.size.max(1)).clamp(-100, 0),
            "v" => self.state.place = if on { Place::Skip } else { Place::Body },
            // ---- paragraphs ----
            "pard" => {
                self.state.paragraph = plain_paragraph();
                (self.state.outline, self.state.list, self.state.nest, self.state.edge) = (None, None, 0, None);
            }
            "ql" => self.state.paragraph.align = Align::Left,
            "qc" => self.state.paragraph.align = Align::Center,
            "qr" => self.state.paragraph.align = Align::Right,
            "qj" => self.state.paragraph.align = Align::Justify,
            "qd" => self.state.paragraph.align = Align::Distribute,
            "li" => self.state.paragraph.left = hwp,
            "ri" => self.state.paragraph.right = hwp,
            "fi" => self.state.paragraph.indent = hwp,
            "sb" => self.state.paragraph.before = hwp.max(0),
            "sa" => self.state.paragraph.after = hwp.max(0),
            "sl" => self.state.paragraph.line = match value {
                0 => LineSpacing::Percent(120),
                value if value < 0 => LineSpacing::Fixed(-hwp),
                _ => LineSpacing::AtLeast(hwp),
            },
            "slmult" if value == 1 => {
                if let LineSpacing::AtLeast(height) = self.state.paragraph.line {
                    self.state.paragraph.line = LineSpacing::Percent((f64::from(height) / 1200.0 * 120.0).round() as i32);
                }
            }
            "keepn" => self.state.paragraph.keep_with_next = on,
            "keep" => self.state.paragraph.keep_lines = on,
            "pagebb" => self.state.paragraph.page_break_before = on,
            "widctlpar" => self.state.paragraph.widow_control = on,
            "outlinelevel" => self.state.outline = (0..9).contains(&value).then_some(value as u8),
            "cbpat" => self.state.paragraph.fill = self.color(value),
            "tx" => {
                let last = self.state.paragraph.tabs.last_mut().filter(|stop| stop.position == i32::MIN);
                match last {
                    Some(stop) => stop.position = hwp,
                    None => self.state.paragraph.tabs.push(TabStop { position: hwp, kind: TabKind::Left, dotted: false }),
                }
            }
            "tqr" => self.open_tab().kind = TabKind::Right,
            "tqc" => self.open_tab().kind = TabKind::Center,
            "tqdec" => self.open_tab().kind = TabKind::Decimal,
            "tldot" | "tlmdot" | "tlhyph" | "tlul" => self.open_tab().dotted = true,
            // ---- borders ----
            "brdrl" | "brdrr" | "brdrt" | "brdrb" | "clbrdrl" | "clbrdrr" | "clbrdrt" | "clbrdrb" => {
                self.state.border_of_cell = name.starts_with("cl");
                self.state.edge = "lrtb".find(&name[name.len() - 1..]);
            }
            "brdrs" | "brdrth" | "brdrhair" => self.border(|edge| *edge = Edge::solid(edge.width.max(26), edge.color)),
            "brdrdb" => self.border(|edge| (edge.kind, edge.width) = (EdgeKind::Double, edge.width.max(50))),
            "brdrdash" | "brdrdashsm" | "brdrdashd" | "brdrdashdd" => self.border(|edge| (edge.kind, edge.width) = (EdgeKind::Dash, edge.width.max(26))),
            "brdrdot" => self.border(|edge| (edge.kind, edge.width) = (EdgeKind::Dot, edge.width.max(26))),
            "brdrnone" | "brdrnil" => self.border(|edge| *edge = Edge::default()),
            "brdrw" => self.border(|edge| edge.width = (f64::from(value) * 2540.0 / 1440.0).round().max(10.0) as i32),
            "brdrcf" => {
                let color = self.color(value).unwrap_or(0);
                self.border(|edge| edge.color = color);
            }
            // ---- tables ----
            "trowd" => { self.row = Row::default(); self.state.edge = None; }
            "trleft" => self.row.left = hwp,
            "trrh" => self.row.height = hwp.abs(),
            "trhdr" => self.row.header = true,
            "trqc" => self.row.align = Align::Center,
            "trqr" => self.row.align = Align::Right,
            "trql" => self.row.align = Align::Left,
            "clvmgf" => self.row.current.merge_first = true,
            "clvmrg" => self.row.current.merge_next = true,
            "clmgf" => self.row.current.across_first = true,
            "clmrg" => self.row.current.across_next = true,
            "clvertalc" => self.row.current.vertical = CellAlign::Center,
            "clvertalb" => self.row.current.vertical = CellAlign::Bottom,
            "clcbpat" => self.row.current.fill = self.color(value),
            // Word writes the top margin under l and the left one under t.
            "clpadt" => self.row.current.margins[0] = Some(hwp.max(0)),
            "clpadr" => self.row.current.margins[1] = Some(hwp.max(0)),
            "clpadl" => self.row.current.margins[2] = Some(hwp.max(0)),
            "clpadb" => self.row.current.margins[3] = Some(hwp.max(0)),
            "cellx" => {
                let mut cell = std::mem::take(&mut self.row.current);
                cell.end = hwp;
                self.row.ends.push(cell);
                self.state.edge = None;
            }
            "intbl" => self.state.nest = self.state.nest.max(1),
            "itap" => self.state.nest = value.clamp(0, 20) as usize,
            "cell" => { self.state.nest = self.state.nest.max(1); self.end_cell(1); }
            "nestcell" => { let nest = self.state.nest.max(2); self.end_cell(nest); }
            "row" => self.end_row(1),
            "nestrow" => { let nest = self.deepest(); self.end_row(nest); }
            _ => {}
        }
    }

    fn open_tab(&mut self) -> &mut TabStop {
        let tabs = &mut self.state.paragraph.tabs;
        if tabs.last().is_none_or(|stop| stop.position != i32::MIN) {
            tabs.push(TabStop { position: i32::MIN, kind: TabKind::Left, dotted: false });
        }
        tabs.last_mut().expect("just added")
    }

    fn color(&self, index: i32) -> Option<u32> {
        self.colors.get(usize::try_from(index).ok()?).copied().flatten()
    }

    fn border(&mut self, change: impl FnOnce(&mut Edge)) {
        let Some(side) = self.state.edge else { return };
        change(if self.state.border_of_cell { &mut self.row.current.borders[side] } else { &mut self.state.paragraph.borders[side] });
    }

    fn open_area(&mut self, ended: Ended) {
        self.mark_end(ended);
        self.areas.push(Gathered::default());
        self.state.paragraph = plain_paragraph();
        (self.state.nest, self.state.list, self.state.outline) = (0, None, None);
    }

    fn field_result(&mut self) {
        let instruction = self.instructions.last().cloned().unwrap_or_default();
        match field_kind(&instruction) {
            // The shown number is remade on each page.
            Field::Page | Field::Pages => self.state.place = Place::Skip,
            Field::Link(target) => {
                self.inline(|_| Inline::LinkStart(target));
                let field = self.stack.iter_mut().rev().find_map(|(_, ended)| match ended {
                    Some(Ended::Field(linked)) => Some(linked),
                    _ => None,
                });
                if let Some(linked) = field { *linked = true; }
            }
            Field::Other => {}
        }
    }

    fn end(&mut self, ended: Ended) {
        match ended {
            Ended::Field(linked) => {
                let instruction = self.instructions.pop().unwrap_or_default();
                let look = self.look();
                let Some(area) = self.areas.last_mut() else { return };
                match field_kind(&instruction) {
                    Field::Page => area.inlines.push(Inline::PageNumber(look)),
                    Field::Pages => area.inlines.push(Inline::PageCount(look)),
                    _ if linked => area.inlines.push(Inline::LinkEnd),
                    _ => {}
                }
            }
            Ended::Instruction | Ended::ListText | Ended::LevelText => {}
            Ended::Picture => self.end_picture(),
            Ended::Shape => {
                self.shape_read = self.shape.take().is_some_and(|shape| shape.read);
                if !self.shape_read {
                    self.flow.losses.insert(LOST_SHAPES);
                }
            }
            Ended::Header(header, kind) => {
                let blocks = self.close_area();
                let list = if header { &mut self.section.headers } else { &mut self.section.footers };
                if !list.iter().any(|(known, _)| *known == kind) {
                    list.push((kind, blocks));
                }
            }
            Ended::Note(end) => {
                let blocks = self.close_area();
                let look = TextLook { superscript: false, ..self.look() };
                if let Some(area) = self.areas.last_mut() {
                    area.inlines.push(Inline::Note { end, blocks, look });
                }
            }
            Ended::Bookmark => {
                let name = self.text.trim().to_owned();
                if let Some(area) = self.areas.last_mut() {
                    area.inlines.push(Inline::Bookmark(name));
                }
            }
            Ended::Title => self.flow.title = self.text.trim().to_owned(),
            Ended::Font => {
                let name = self.text.trim().trim_end_matches(';').trim().to_owned();
                if let Some(font) = self.fonts.get_mut(&self.font) { font.0 = name; }
                self.text.clear();
            }
            Ended::Level => {
                let (kind, start, text) = std::mem::take(&mut self.level);
                let mut letters = text.chars();
                let count = letters.next().map_or(0, |count| count as usize);
                let shown: String = letters.take(count).collect();
                self.list.levels.push(if kind == 23 {
                    ListLevel::bullet(readable_bullet(shown.chars().next().unwrap_or('●')))
                } else {
                    let pattern: String = shown.chars().map(|letter| if (letter as u32) < 9 { format!("^{}", letter as u32 + 1) } else { letter.to_string() }).collect();
                    ListLevel::number(format_of_kind(kind), &pattern, start)
                });
            }
            Ended::List => {
                let list = std::mem::take(&mut self.list);
                let index = self.flow.add_list(list);
                self.definitions.insert(self.list_id, index);
            }
            Ended::Override => { self.overrides.insert(self.ls, self.list_id); }
        }
    }

    fn close_area(&mut self) -> Vec<Block> {
        self.end_paragraph_if_open();
        let Some(mut area) = self.areas.pop() else { return Vec::new() };
        close_tables(&mut area, 0);
        area.levels.pop().map(|level| level.blocks).unwrap_or_default()
    }

    fn end_picture(&mut self) {
        let picture = std::mem::take(&mut self.picture);
        let data = with_file_header(picture.digits, picture.kind, (picture.width, picture.height));
        let Some(extension) = image_extension(&data) else { return };
        let room = self.section.page.column_width();
        let natural = natural_size(image_size(&data).unwrap_or((200, 200)), room);
        let size = |goal: i32, scale: i32, natural: i32| if goal > 0 { (i64::from(goal) * i64::from(scale.clamp(1, 1000)) / 100) as i32 } else { natural };
        let (width, height) = (size(picture.width, picture.scale.0, natural.0).max(100), size(picture.height, picture.scale.1, natural.1).max(100));
        let image = self.flow.add_image(data, extension);
        let page = &self.section.page;
        let (mut width, mut height, mut place) = (width, height, None);
        if let Some(shape) = &mut self.shape {
            shape.read = true;
            if shape.right > shape.left && shape.bottom > shape.top {
                (width, height) = (shape.right - shape.left, shape.bottom - shape.top);
            }
            // Both ways are measured from where its height is.
            let aside = match shape.from_page {
                (false, true) => page.left,
                (true, false) => -page.left,
                _ => 0,
            };
            place = Some(PicturePlace {
                x: shape.left + aside, y: shape.top, from_paper: shape.from_page.1,
                wrap: match shape.wrap {
                    1 => Wrap::TopAndBottom,
                    3 if shape.behind => Wrap::Behind,
                    3 => Wrap::InFront,
                    _ => Wrap::Square,
                },
            });
        }
        // The group around the picture says where it belongs.
        if let Some(area) = self.areas.last_mut() {
            area.inlines.push(Inline::Picture(FlowPicture { image, width, height, place, ..FlowPicture::default() }));
        }
    }

    fn level(&mut self, depth: usize) -> Option<&mut Level> {
        let area = self.areas.last_mut()?;
        while area.levels.len() <= depth {
            area.levels.push(Level::default());
        }
        area.levels.get_mut(depth)
    }

    fn deepest(&self) -> usize {
        self.areas.last().map_or(1, |area| area.levels.len().saturating_sub(1).max(1))
    }

    fn end_paragraph_if_open(&mut self) {
        if self.areas.last().is_some_and(|area| !area.inlines.is_empty() || !area.mark.is_empty()) {
            self.end_paragraph();
        }
    }

    fn end_paragraph(&mut self) {
        if self.state.place == Place::Skip {
            return;
        }
        let look = self.look();
        let nest = self.state.nest;
        let Some(area) = self.areas.last_mut() else { return };
        close_tables(area, nest);
        let mut paragraph = FlowParagraph {
            style: hanging(self.state.paragraph.clone()), outline: self.state.outline, look, inlines: std::mem::take(&mut area.inlines),
            page_break: std::mem::take(&mut self.page_break), ..FlowParagraph::default()
        };
        paragraph.style.tabs.retain(|stop| stop.position != i32::MIN);
        let mark = std::mem::take(&mut area.mark);
        let list = self.state.list.and_then(|(ls, level)| Some((*self.definitions.get(self.overrides.get(&ls)?)?, level)));
        if let Some((index, level)) = list {
            let (marker, number) = self.counter.next(index, &self.flow.lists[index], level);
            paragraph.list = Some(ListMark { list: index, level, marker, number });
        } else if !mark.trim().is_empty() {
            // An old list keeps its mark as text.
            let look = paragraph.look.clone();
            paragraph.inlines.insert(0, Inline::Text(format!("{} ", mark.trim()), look));
        }
        if let Some(level) = self.level(nest) {
            level.blocks.push(Block::Paragraph(paragraph));
        }
    }

    fn end_cell(&mut self, nest: usize) {
        let before = std::mem::replace(&mut self.state.nest, nest);
        let holds = self.areas.last().is_some_and(|area| {
            !area.inlines.is_empty() || area.levels.get(nest).is_none_or(|level| level.blocks.is_empty()) || area.levels.len() > nest + 1
        });
        if holds {
            self.end_paragraph();
        }
        self.state.nest = before;
        if let Some(level) = self.level(nest) {
            let mut blocks = std::mem::take(&mut level.blocks);
            if let [.., Block::Table(_), Block::Paragraph(last)] = blocks.as_slice() && last.is_empty() {
                blocks.pop();
            }
            level.cells.push(blocks);
        }
    }

    fn end_row(&mut self, nest: usize) {
        let row = self.row.clone();
        if let Some(level) = self.level(nest) {
            let cells = std::mem::take(&mut level.cells);
            if !cells.is_empty() {
                level.rows.push((row, cells));
            }
        }
        if let Some(area) = self.areas.last_mut() {
            area.inlines.clear();
        }
    }

    fn end_section(&mut self) {
        let blocks = match self.areas.first_mut() {
            Some(area) => {
                close_tables(area, 0);
                area.levels.first_mut().map(|level| std::mem::take(&mut level.blocks)).unwrap_or_default()
            }
            None => Vec::new(),
        };
        let next = FlowSection { page: self.section.page.clone(), headers: self.section.headers.clone(), footers: self.section.footers.clone(), ..FlowSection::default() };
        let mut done = std::mem::replace(&mut self.section, next);
        done.page.header = done.page.header.min(done.page.top);
        done.page.footer = done.page.footer.min(done.page.bottom);
        if !blocks.is_empty() || self.flow.sections.is_empty() {
            done.blocks = blocks;
            self.flow.sections.push(done);
        }
    }
}

/// A bitmap (`dib`) or metafile (`wmf`) kept inside a document as the file it would be; other
/// kinds are files already. `size` is how large it is shown.
pub fn with_file_header(mut data: Vec<u8>, kind: &str, size: (i32, i32)) -> Vec<u8> {
    if kind == "dib" && data.len() > 40 {
        // A bitmap without its file header: where the pixels begin is worked out.
        let word = |at: usize| u32::from_le_bytes([data[at], data[at + 1], data[at + 2], data[at + 3]]);
        let bits = u32::from(u16::from_le_bytes([data[14], data[15]]));
        let colors = if bits <= 8 { if word(32) > 0 { word(32) } else { 1 << bits } } else { 0 };
        let mut file = b"BM".to_vec();
        file.extend_from_slice(&(data.len() as u32 + 14).to_le_bytes());
        file.extend_from_slice(&[0; 4]);
        file.extend_from_slice(&14u32.wrapping_add(word(0)).wrapping_add(colors.wrapping_mul(4)).to_le_bytes());
        file.append(&mut data);
        return file;
    }
    if kind == "wmf" && !data.starts_with(&[0xD7, 0xCD, 0xC6, 0x9A]) {
        // Placed metafiles say their size first.
        let (width, height) = ((size.0.max(100) / 5).min(32_000) as i16, (size.1.max(100) / 5).min(32_000) as i16);
        let mut head = vec![0xD7, 0xCD, 0xC6, 0x9A, 0, 0, 0, 0, 0, 0];
        head.extend_from_slice(&width.to_le_bytes());
        head.extend_from_slice(&height.to_le_bytes());
        head.extend_from_slice(&1440u16.to_le_bytes());
        head.extend_from_slice(&[0; 4]);
        let sum = head.chunks_exact(2).fold(0u16, |sum, pair| sum ^ u16::from_le_bytes([pair[0], pair[1]]));
        head.extend_from_slice(&sum.to_le_bytes());
        head.append(&mut data);
        return head;
    }
    data
}

/// Makes tables of the rows gathered deeper than `nest` and puts them where they belong.
fn close_tables(area: &mut Gathered, nest: usize) {
    if area.levels.is_empty() {
        area.levels.push(Level::default());
    }
    while area.levels.len() > nest + 1 {
        let Some(mut level) = area.levels.pop() else { return };
        let rows = std::mem::take(&mut level.rows);
        let Some(outer) = area.levels.last_mut() else { return };
        if !rows.is_empty() {
            outer.blocks.push(Block::Table(table(rows)));
        }
        outer.blocks.append(&mut level.blocks);
        for mut cell in level.cells {
            outer.blocks.append(&mut cell);
        }
    }
}

/// Rows whose cells end at different places become one grid.
pub fn table(rows: Vec<(Row, Vec<Vec<Block>>)>) -> FlowTable {
    let mut edges: Vec<i32> = rows.iter().flat_map(|(row, _)| row.ends.iter().map(|cell| cell.end).chain([row.left])).collect();
    edges.sort_unstable();
    // Edges nearer than about a millimetre are one.
    edges.dedup_by(|next, known| (*next - *known).abs() < 300);
    let nearest = |position: i32| edges.iter().enumerate().min_by_key(|(_, edge)| (**edge - position).abs()).map_or(0, |(index, _)| index);
    let columns = edges.len().saturating_sub(1).max(1);
    let mut table = FlowTable {
        rows: rows.len().min(65_000) as u16, page_break: true, align: rows.first().map_or(Align::Left, |(row, _)| if row.align == Align::Justify { Align::Left } else { row.align }),
        repeat_header: rows.first().is_some_and(|(row, _)| row.header), ..FlowTable::default()
    };
    let mut open: HashMap<usize, usize> = HashMap::new();
    let mut widths = Vec::new();
    for (index, (row, cells)) in rows.into_iter().enumerate().take(65_000) {
        let mut cells = cells.into_iter();
        let mut start = row.left;
        let mut setups = row.ends.into_iter().peekable();
        while let Some(mut setup) = setups.next() {
            let blocks = cells.next().unwrap_or_default();
            if setup.across_first {
                while let Some(next) = setups.next_if(|next| next.across_next) {
                    setup.end = next.end;
                    setup.borders[1] = next.borders[1];
                    cells.next();
                }
            }
            let (from, to) = (nearest(start), nearest(setup.end));
            start = setup.end;
            if to <= from {
                continue;
            }
            if setup.merge_next && let Some(above) = open.get(&from).copied() {
                let cell: &mut FlowCell = &mut table.cells[above];
                cell.row_span += 1;
                cell.borders[3] = setup.borders[3];
                continue;
            }
            if setup.merge_first { open.insert(from, table.cells.len()); } else { open.remove(&from); }
            widths.push((from, to - from, edges[to] - edges[from]));
            table.cells.push(FlowCell {
                row: index as u16, column: from as u16, row_span: 1, column_span: (to - from) as u16, height: row.height, borders: setup.borders,
                margins: [setup.margins[0].unwrap_or(540), setup.margins[1].unwrap_or(540), setup.margins[2].unwrap_or(0), setup.margins[3].unwrap_or(0)],
                fill: setup.fill, vertical: setup.vertical, header: row.header, blocks,
            });
        }
    }
    table.columns = if edges.len() > 1 { edges.windows(2).map(|pair| (pair[1] - pair[0]).max(200)).collect() } else { solve_columns(columns, &widths) };
    table
}
