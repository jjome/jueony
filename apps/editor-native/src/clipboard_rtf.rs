//! Rich Text Format read into the same plain HTML [`super::markup`] makes: paragraphs, character
//! shapes, tables and pictures.

use std::fmt::Write;

windows::core::link!("kernel32.dll" "system" fn MultiByteToWideChar(page: u32, flags: u32, bytes: *const u8, count: i32, wide: *mut u16, room: i32) -> i32);

/// `bytes` in the code page `page` (0: the system's) as text.
pub(super) fn system_text(bytes: &[u8], page: u32) -> String {
    let Ok(count) = i32::try_from(bytes.len()) else { return String::new() };
    if count == 0 {
        return String::new();
    }
    let length = unsafe { MultiByteToWideChar(page, 0, bytes.as_ptr(), count, std::ptr::null_mut(), 0) };
    let mut wide = vec![0u16; usize::try_from(length).unwrap_or(0)];
    let written = unsafe { MultiByteToWideChar(page, 0, bytes.as_ptr(), count, wide.as_mut_ptr(), length) };
    wide.truncate(usize::try_from(written).unwrap_or(0));
    String::from_utf16_lossy(&wide)
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Part {
    Body,
    Fonts,
    Colors,
    Picture,
    Skip,
}

#[derive(Clone)]
struct State {
    part: Part,
    font: usize,
    size: i32,
    bold: bool,
    italic: bool,
    underline: bool,
    strike: bool,
    hidden: bool,
    color: usize,
    highlight: usize,
    script: i8,
    /// Characters after a `\u` that stand for it in old programs.
    fallback: usize,
    align: &'static str,
    left: i32,
    right: i32,
    first: i32,
    before: i32,
    after: i32,
    spacing: (i32, bool),
    in_table: bool,
}

#[derive(Clone, Default)]
struct CellShape {
    right: i32,
    vertical: &'static str,
    /// Starts or goes on with cells merged down; with cells merged across.
    down: i8,
    across: i8,
    fill: usize,
    borders: [Option<(&'static str, i32, usize)>; 4],
}

#[derive(Default)]
struct Cell {
    shape: CellShape,
    html: String,
}

struct Reader {
    fonts: Vec<(usize, u32, String)>,
    colors: Vec<Option<String>>,
    /// The entry of the colour table being read.
    mixing: Option<[u8; 3]>,
    page: u32,
    out: String,
    line: String,
    row_shape: Vec<CellShape>,
    next_shape: CellShape,
    side: Option<usize>,
    cell_html: String,
    cells: Vec<String>,
    rows: Vec<Vec<Cell>>,
    bytes: Vec<u8>,
    picture: Vec<u8>,
    picture_kind: &'static str,
    picture_size: (i32, i32),
    picture_scale: (i32, i32),
    half: Option<u8>,
    high: Option<u16>,
}

/// The document `rtf` as plain HTML; None when it holds nothing to paste.
pub(super) fn to_html(rtf: &[u8]) -> Option<String> {
    let start = rtf.windows(5).position(|part| part == b"{\\rtf")?;
    let end = rtf.iter().rposition(|byte| *byte == b'}').map_or(rtf.len(), |at| at + 1);
    let rtf = rtf.get(start..end)?;
    let mut reader = Reader {
        fonts: Vec::new(), colors: Vec::new(), mixing: None, page: 949, out: String::new(), line: String::new(), row_shape: Vec::new(),
        next_shape: CellShape::default(), side: None, cell_html: String::new(), cells: Vec::new(), rows: Vec::new(), bytes: Vec::new(),
        picture: Vec::new(), picture_kind: "", picture_size: (0, 0), picture_scale: (100, 100), half: None, high: None,
    };
    reader.read(rtf);
    (reader.out.contains("<p") || reader.out.contains("<table")).then_some(reader.out)
}

impl State {
    fn new() -> Self {
        Self {
            part: Part::Body, font: 0, size: 0, bold: false, italic: false, underline: false, strike: false, hidden: false, color: 0,
            highlight: 0, script: 0, fallback: 1, align: "", left: 0, right: 0, first: 0, before: 0, after: 0, spacing: (0, false),
            in_table: false,
        }
    }

    fn plain(&mut self) {
        (self.size, self.bold, self.italic, self.underline, self.strike) = (0, false, false, false, false);
        (self.hidden, self.color, self.highlight, self.script) = (false, 0, 0, 0);
    }

    fn paragraph(&mut self) {
        (self.align, self.left, self.right, self.first) = ("", 0, 0, 0);
        (self.before, self.after, self.spacing, self.in_table) = (0, 0, (0, false), false);
    }
}

impl Reader {
    fn read(&mut self, rtf: &[u8]) {
        let mut state = State::new();
        let mut stack: Vec<State> = Vec::new();
        let mut skip = 0usize;
        let mut starred = false;
        let mut at = 0;
        while at < rtf.len() {
            let byte = rtf[at];
            match byte {
                b'{' => {
                    self.flush_bytes(&state);
                    if stack.len() > 2000 {
                        return;
                    }
                    stack.push(state.clone());
                    skip = 0;
                    starred = false;
                    at += 1;
                }
                b'}' => {
                    self.flush_bytes(&state);
                    let Some(outer) = stack.pop() else { break };
                    if state.part == Part::Picture && outer.part != Part::Picture {
                        self.end_picture(&outer);
                    }
                    state = outer;
                    skip = 0;
                    starred = false;
                    at += 1;
                    if stack.is_empty() {
                        break;
                    }
                }
                b'\\' => {
                    let Some(&next) = rtf.get(at + 1) else { break };
                    if next == b'\'' {
                        let hex = rtf.get(at + 2..at + 4).and_then(|digits| std::str::from_utf8(digits).ok())
                            .and_then(|digits| u8::from_str_radix(digits, 16).ok());
                        at += 4;
                        if skip > 0 {
                            skip -= 1;
                        } else if let Some(value) = hex {
                            self.byte(value, &state);
                        }
                        continue;
                    }
                    if !next.is_ascii_alphabetic() {
                        at += 2;
                        match next {
                            b'*' => starred = true,
                            b'\\' | b'{' | b'}' => {
                                if skip > 0 { skip -= 1 } else { self.byte(next, &state) }
                            }
                            b'~' => self.character(' ', &state),
                            b'_' => self.character('-', &state),
                            b'\r' | b'\n' => self.end_line(&state),
                            _ => {}
                        }
                        continue;
                    }
                    let mut end = at + 1;
                    while end < rtf.len() && rtf[end].is_ascii_alphabetic() {
                        end += 1;
                    }
                    let word = std::str::from_utf8(&rtf[at + 1..end]).unwrap_or("");
                    let number_at = end;
                    if rtf.get(end) == Some(&b'-') {
                        end += 1;
                    }
                    while end < rtf.len() && rtf[end].is_ascii_digit() {
                        end += 1;
                    }
                    let number = std::str::from_utf8(&rtf[number_at..end]).ok().and_then(|digits| digits.parse::<i32>().ok());
                    if rtf.get(end) == Some(&b' ') {
                        end += 1;
                    }
                    at = end;
                    if word == "bin" {
                        let length = usize::try_from(number.unwrap_or(0)).unwrap_or(0).min(rtf.len() - at);
                        if state.part == Part::Picture {
                            self.picture.extend_from_slice(&rtf[at..at + length]);
                        }
                        at += length;
                        continue;
                    }
                    if word == "u" {
                        self.flush_bytes(&state);
                        self.unit(number.unwrap_or(0) as u16, &state);
                        skip = state.fallback;
                        continue;
                    }
                    self.flush_bytes(&state);
                    self.word(word, number, std::mem::take(&mut starred), &mut state);
                }
                b'\r' | b'\n' => at += 1,
                _ => {
                    at += 1;
                    if skip > 0 {
                        skip -= 1;
                    } else {
                        self.byte(byte, &state);
                    }
                }
            }
        }
        self.flush_bytes(&state);
        if !self.line.is_empty() {
            self.end_line(&state);
        }
        self.end_table();
    }

    fn byte(&mut self, value: u8, state: &State) {
        match state.part {
            Part::Picture => {
                let digit = match value {
                    b'0'..=b'9' => value - b'0',
                    b'a'..=b'f' => value - b'a' + 10,
                    b'A'..=b'F' => value - b'A' + 10,
                    _ => return,
                };
                match self.half.take() {
                    Some(high) => self.picture.push(high << 4 | digit),
                    None => self.half = Some(digit),
                }
            }
            Part::Skip => {}
            Part::Colors if value == b';' => {
                let color = self.mixing.take().map(|[red, green, blue]| format!("#{red:02x}{green:02x}{blue:02x}"));
                self.colors.push(color);
            }
            Part::Colors => {}
            _ => self.bytes.push(value),
        }
    }

    fn flush_bytes(&mut self, state: &State) {
        if self.bytes.is_empty() {
            return;
        }
        let bytes = std::mem::take(&mut self.bytes);
        let page = self.fonts.iter().find(|(id, _, _)| *id == state.font).map(|(_, page, _)| *page).filter(|page| *page != 0).unwrap_or(self.page);
        let text = system_text(&bytes, page);
        match state.part {
            Part::Fonts => self.font_name(&text, state),
            Part::Body => self.text(&text, state),
            _ => {}
        }
    }

    fn font_name(&mut self, text: &str, state: &State) {
        if let Some(font) = self.fonts.iter_mut().find(|(id, _, _)| *id == state.font) {
            let (name, ended) = text.split_once(';').map_or((text, false), |(name, _)| (name, true));
            if !font.2.ends_with(';') {
                font.2.push_str(name);
                if ended {
                    font.2.push(';');
                }
            }
        }
    }

    fn unit(&mut self, unit: u16, state: &State) {
        if (0xD800..0xDC00).contains(&unit) {
            self.high = Some(unit);
            return;
        }
        let character = match self.high.take() {
            Some(high) => char::decode_utf16([high, unit]).next().and_then(Result::ok),
            None => char::from_u32(u32::from(unit)),
        };
        if let Some(character) = character {
            self.character(character, state);
        }
    }

    fn character(&mut self, character: char, state: &State) {
        self.flush_bytes(state);
        let mut text = [0; 4];
        let text = character.encode_utf8(&mut text);
        match state.part {
            Part::Fonts => self.font_name(text, state),
            Part::Body => self.text(text, state),
            _ => {}
        }
    }

    fn text(&mut self, text: &str, state: &State) {
        if state.hidden || text.is_empty() {
            return;
        }
        let css = self.character_css(state);
        let mut escaped = String::new();
        super::markup::escape(&mut escaped, &text.chars().filter(|c| !c.is_control() || *c == '\t').collect::<String>());
        if escaped.is_empty() {
            return;
        }
        // Letters written one by one go on in the same span.
        let open = format!("<span style=\"{css}\">");
        let same = self.line.rfind("<span").is_some_and(|at| self.line[at..].starts_with(&open)) && self.line.ends_with("</span>");
        if same && !css.is_empty() {
            self.line.truncate(self.line.len() - "</span>".len());
            let _ = write!(self.line, "{escaped}</span>");
        } else if css.is_empty() {
            self.line.push_str(&escaped);
        } else {
            let _ = write!(self.line, "{open}{escaped}</span>");
        }
    }

    fn character_css(&self, state: &State) -> String {
        let mut css = String::new();
        if let Some((_, _, name)) = self.fonts.iter().find(|(id, _, _)| *id == state.font) {
            let name = name.trim_end_matches(';').trim();
            if !name.is_empty() && !name.contains(['"', '<', '>', ':', ';', '&']) {
                let _ = write!(css, "font-family:{name};");
            }
        }
        if state.size > 0 {
            let _ = write!(css, "font-size:{:.1}pt;", f64::from(state.size) / 2.0);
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
        if let Some(color) = self.color(state.color) {
            let _ = write!(css, "color:{color};");
        }
        if let Some(color) = self.color(state.highlight) {
            let _ = write!(css, "background-color:{color};");
        }
        match state.script {
            1 => css.push_str("vertical-align:super;"),
            -1 => css.push_str("vertical-align:sub;"),
            _ => {}
        }
        css
    }

    fn color(&self, index: usize) -> Option<&str> {
        if index == 0 { None } else { self.colors.get(index)?.as_deref() }
    }

    fn end_line(&mut self, state: &State) {
        let mut css = String::new();
        if !state.align.is_empty() {
            let _ = write!(css, "text-align:{};", state.align);
        }
        for (name, twips) in [
            ("margin-left", state.left.max(0)), ("margin-right", state.right.max(0)), ("text-indent", state.first),
            ("margin-top", state.before.max(0)), ("margin-bottom", state.after.max(0)),
        ] {
            if twips != 0 {
                let _ = write!(css, "{name}:{:.2}pt;", f64::from(twips) / 20.0);
            }
        }
        match state.spacing {
            (lines, true) if lines > 0 => {
                let _ = write!(css, "line-height:{:.0}%;", f64::from(lines) * 130.0 / 240.0);
            }
            (twips, false) if twips != 0 => {
                let _ = write!(css, "line-height:{:.1}px;", f64::from(twips.abs()) / 15.0);
            }
            _ => {}
        }
        let line = std::mem::take(&mut self.line);
        let paragraph = if css.is_empty() { format!("<p>{line}</p>") } else { format!("<p style=\"{css}\">{line}</p>") };
        if state.in_table {
            self.cell_html.push_str(&paragraph);
        } else {
            self.end_table();
            self.out.push_str(&paragraph);
        }
    }

    fn word(&mut self, word: &str, number: Option<i32>, starred: bool, state: &mut State) {
        let on = number != Some(0);
        let value = number.unwrap_or(0);
        let index = usize::try_from(value).unwrap_or(0);
        match word {
            "fonttbl" => state.part = Part::Fonts,
            "colortbl" => state.part = Part::Colors,
            "pict" => {
                if state.part != Part::Skip {
                    state.part = Part::Picture;
                    self.picture.clear();
                    self.half = None;
                    (self.picture_kind, self.picture_size, self.picture_scale) = ("", (0, 0), (100, 100));
                }
            }
            "stylesheet" | "info" | "header" | "footer" | "headerl" | "headerr" | "headerf" | "footerl" | "footerr" | "footerf"
            | "footnote" | "listtable" | "listoverridetable" | "generator" | "themedata" | "colorschememapping" | "datastore"
            | "latentstyles" | "nonshppict" | "fldinst" | "xe" | "tc" | "bkmkstart" | "bkmkend" | "annotation" | "objdata" | "objclass"
            | "rsidtbl" | "mmathPr" | "pgdsctbl" | "filetbl" | "revtbl" | "template" | "panose" | "falt" | "sp" | "picprop" | "blipuid" => state.part = Part::Skip,
            "shppict" | "fldrslt" | "shptxt" | "result" | "pntext" => {}
            _ if starred => state.part = Part::Skip,
            "ansicpg" => self.page = u32::try_from(value).unwrap_or(0),
            "uc" => state.fallback = index.min(16),
            "f" if state.part == Part::Fonts => {
                state.font = index;
                self.fonts.push((index, 0, String::new()));
            }
            "fcharset" => {
                let page = match value {
                    129 => 949,
                    128 => 932,
                    134 => 936,
                    136 => 950,
                    0 | 1 => 0,
                    161 => 1253,
                    162 => 1254,
                    204 => 1251,
                    238 => 1250,
                    2 => 1252,
                    _ => 0,
                };
                if let Some(font) = self.fonts.iter_mut().find(|(id, _, _)| *id == state.font) {
                    font.1 = page;
                }
            }
            "red" | "green" | "blue" if state.part == Part::Colors => {
                let part = match word { "red" => 0, "green" => 1, _ => 2 };
                self.mixing.get_or_insert([0; 3])[part] = value.clamp(0, 255) as u8;
            }
            "pngblip" => self.picture_kind = "png",
            "jpegblip" => self.picture_kind = "jpeg",
            "emfblip" | "wmetafile" => self.picture_kind = "metafile",
            "dibitmap" => self.picture_kind = "dib",
            "picwgoal" => self.picture_size.0 = value,
            "pichgoal" => self.picture_size.1 = value,
            "picscalex" => self.picture_scale.0 = value.clamp(1, 1000),
            "picscaley" => self.picture_scale.1 = value.clamp(1, 1000),
            _ if state.part != Part::Body => {}
            "f" => state.font = index,
            "fs" => state.size = value,
            "b" => state.bold = on,
            "i" => state.italic = on,
            "ul" | "ulw" | "uld" | "uldb" | "uldash" | "ulth" | "ulwave" => state.underline = on,
            "ulnone" => state.underline = false,
            "strike" | "striked" => state.strike = on,
            "v" => state.hidden = on,
            "cf" => state.color = index,
            "cb" | "highlight" | "chcbpat" => state.highlight = index,
            "super" => state.script = i8::from(on),
            "sub" => state.script = -i8::from(on),
            "nosupersub" => state.script = 0,
            "plain" => state.plain(),
            "pard" => state.paragraph(),
            "ql" => state.align = "left",
            "qr" => state.align = "right",
            "qc" => state.align = "center",
            "qj" | "qd" => state.align = "justify",
            "li" | "lin" => state.left = value,
            "ri" | "rin" => state.right = value,
            "fi" => state.first = value,
            "sb" => state.before = value,
            "sa" => state.after = value,
            "sl" => state.spacing.0 = value,
            "slmult" => state.spacing.1 = value == 1,
            "intbl" => state.in_table = true,
            "par" | "sect" | "page" => self.end_line(state),
            "line" | "softline" => self.line.push_str("<br>"),
            "tab" => self.character('\t', state),
            "emdash" => self.character('—', state),
            "endash" => self.character('–', state),
            "lquote" => self.character('‘', state),
            "rquote" => self.character('’', state),
            "ldblquote" => self.character('“', state),
            "rdblquote" => self.character('”', state),
            "bullet" => self.character('•', state),
            "emspace" | "enspace" | "qmspace" => self.character(' ', state),
            // A table in a table goes in as lines of its cells.
            "nestcell" => self.character('\t', state),
            "nestrow" => self.line.push_str("<br>"),
            "cell" => {
                state.in_table = true;
                if !self.line.is_empty() || self.cell_html.is_empty() {
                    self.end_line(state);
                }
                self.cells.push(std::mem::take(&mut self.cell_html));
            }
            "trowd" => {
                self.row_shape.clear();
                self.next_shape = CellShape::default();
            }
            "clvmgf" => self.next_shape.down = 1,
            "clvmrg" => self.next_shape.down = 2,
            "clmgf" => self.next_shape.across = 1,
            "clmrg" => self.next_shape.across = 2,
            "clvertalt" => self.next_shape.vertical = "top",
            "clvertalc" => self.next_shape.vertical = "middle",
            "clvertalb" => self.next_shape.vertical = "bottom",
            "clcbpat" => self.next_shape.fill = index,
            "clbrdrt" => self.side = Some(0),
            "clbrdrr" => self.side = Some(1),
            "clbrdrb" => self.side = Some(2),
            "clbrdrl" => self.side = Some(3),
            "trbrdrt" | "trbrdrr" | "trbrdrb" | "trbrdrl" | "trbrdrh" | "trbrdrv" | "brdrt" | "brdrb" | "brdrl" | "brdrr" => self.side = None,
            "brdrs" | "brdrth" | "brdrdot" | "brdrdash" | "brdrdb" | "brdrhair" => {
                if let Some(side) = self.side {
                    let kind = match word {
                        "brdrdot" | "brdrhair" => "dotted",
                        "brdrdash" => "dashed",
                        "brdrdb" => "double",
                        _ => "solid",
                    };
                    self.next_shape.borders[side] = Some((kind, 10, 0));
                }
            }
            "brdrw" => {
                if let Some(border) = self.side.and_then(|side| self.next_shape.borders[side].as_mut()) {
                    border.1 = value.clamp(1, 255);
                }
            }
            "brdrcf" => {
                if let Some(border) = self.side.and_then(|side| self.next_shape.borders[side].as_mut()) {
                    border.2 = index;
                }
            }
            "cellx" => {
                self.side = None;
                let mut shape = std::mem::take(&mut self.next_shape);
                shape.right = value;
                self.row_shape.push(shape);
            }
            "row" => {
                state.in_table = true;
                let cells = std::mem::take(&mut self.cells);
                let shapes = &self.row_shape;
                let row = cells.into_iter().enumerate()
                    .map(|(index, html)| Cell { shape: shapes.get(index).cloned().unwrap_or_default(), html }).collect();
                self.rows.push(row);
            }
            _ => {}
        }
    }

    fn end_picture(&mut self, state: &State) {
        let bytes = std::mem::take(&mut self.picture);
        if bytes.is_empty() || state.part != Part::Body {
            return;
        }
        let (bytes, kind) = match self.picture_kind {
            "png" => (bytes, "png"),
            "jpeg" => (bytes, "jpeg"),
            "metafile" => match crate::ole_insert::any_metafile_picture(&bytes) {
                Some(png) => (png, "png"),
                None => return,
            },
            "dib" => (super::bitmap_file(&bytes).unwrap_or_default(), "bmp"),
            _ => return,
        };
        let natural = jueony_editor_native::Jueony::inline_picture_pixels(&bytes).ok();
        let side = |goal: i32, scale: i32, natural: Option<u32>| {
            if goal > 0 { Some(f64::from(goal) * f64::from(scale) / 100.0 / 15.0) } else { natural.map(f64::from) }
        };
        let width = side(self.picture_size.0, self.picture_scale.0, natural.map(|size| size.0));
        let height = side(self.picture_size.1, self.picture_scale.1, natural.map(|size| size.1));
        if let (Some(width), Some(height)) = (width, height) {
            let _ = write!(
                self.line, "<img src=\"data:image/{kind};base64,{}\" width=\"{width:.0}\" height=\"{height:.0}\">", super::markup::base64(&bytes),
            );
        }
    }

    /// Writes the rows read so far as one table. Cells whose edges differ from row to row share a
    /// grid of all edges.
    fn end_table(&mut self) {
        let rows = std::mem::take(&mut self.rows);
        if rows.is_empty() {
            return;
        }
        let mut edges: Vec<i32> = rows.iter().flatten().map(|cell| cell.shape.right).filter(|right| *right > 0).collect();
        edges.sort_unstable();
        edges.dedup_by(|next, last| (*next - *last).abs() < 10);
        let place = |right: i32| edges.iter().position(|edge| (edge - right).abs() < 10).unwrap_or(edges.len().saturating_sub(1));
        let mut spans: Vec<Vec<(usize, usize)>> = Vec::new();
        for row in &rows {
            let mut from = 0;
            spans.push(row.iter().map(|cell| {
                let to = if cell.shape.right > 0 { place(cell.shape.right) + 1 } else { from + 1 }.max(from + 1);
                let span = (from, to);
                from = to;
                span
            }).collect());
        }
        self.out.push_str("<table>");
        for (index, row) in rows.iter().enumerate() {
            self.out.push_str("<tr>");
            for (at, cell) in row.iter().enumerate() {
                if cell.shape.down == 2 || cell.shape.across == 2 {
                    continue;
                }
                let (from, mut to) = spans[index][at];
                for next in at + 1..row.len() {
                    if row[next].shape.across != 2 {
                        break;
                    }
                    to = spans[index][next].1;
                }
                let down = if cell.shape.down == 1 {
                    1 + rows.iter().zip(&spans).skip(index + 1).take_while(|(row, spans)| {
                        row.iter().zip(spans.iter()).any(|(cell, span)| span.0 == from && cell.shape.down == 2)
                    }).count()
                } else {
                    1
                };
                let start = from.checked_sub(1).and_then(|edge| edges.get(edge)).copied().unwrap_or(0);
                let width = edges.get(to - 1).copied().unwrap_or(0) - start;
                let mut css = String::new();
                if width > 20 {
                    let _ = write!(css, "width:{:.2}pt;", f64::from(width) / 20.0);
                }
                for (side, border) in ["top", "right", "bottom", "left"].iter().zip(&cell.shape.borders) {
                    let _ = match border {
                        Some((kind, width, color)) => write!(
                            css, "border-{side}:{:.2}pt {kind} {};", f64::from(*width) / 20.0, self.color(*color).unwrap_or("#000000"),
                        ),
                        None => write!(css, "border-{side}:none;"),
                    };
                }
                if let Some(color) = self.color(cell.shape.fill) {
                    let _ = write!(css, "background-color:{};", color);
                }
                let _ = write!(css, "vertical-align:{};", if cell.shape.vertical.is_empty() { "top" } else { cell.shape.vertical });
                let _ = write!(self.out, "<td style=\"{css}\"");
                if to - from > 1 {
                    let _ = write!(self.out, " colspan=\"{}\"", to - from);
                }
                if down > 1 {
                    let _ = write!(self.out, " rowspan=\"{down}\"");
                }
                let _ = write!(self.out, ">{}</td>", cell.html);
            }
            self.out.push_str("</tr>");
        }
        self.out.push_str("</table>");
    }
}
