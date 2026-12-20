//! PDF를 오피스 문서로 변환하기 and 그림을 오피스 문서로 변환하기: what a page shows put back into
//! paragraphs, tables and pictures.
use super::flow::*;
use super::hwpx_read::{page_break_paragraph, push_text};
use super::images::{self, Pixels, ReadLine};
use super::pdf_parse::{self, FontLook, Glyph, Page, PdfError, Placed, Shape};
use crate::pdf_ocr_copy::raster;

const MAX_PAGES: usize = 2000;
const LOST_DRAWINGS: &str = "글이 많이 겹친 PDF의 곡선·사선 그림";
const LOST_FORMS: &str = "PDF의 링크·양식·주석";
const READ_PAGES: &str = "글자가 없는 쪽은 Windows 글자 인식으로 읽어 잘못 읽은 글자가 있을 수 있습니다";
const UNREAD_PAGES: &str = "글자가 없는 쪽 일부는 글자를 인식하지 못해 그림만 넣었습니다";

/// Points as HWPUNIT.
fn unit(points: f64) -> i32 {
    (points * 100.0).round() as i32
}

/// What is said when a PDF asks for a password; the window asks for one then.
pub const NEEDS_PASSWORD: &str = "암호가 걸린 PDF입니다. 암호가 맞지 않습니다.";
/// The same when only its owner's password will do.
pub const NEEDS_OWNER: &str = "내용을 복사할 수 없게 한 PDF입니다. 만든 사람의 권한 암호가 있어야 변환할 수 있습니다.";

pub fn read_pdf(data: &[u8], password: &str) -> Result<Flow, &'static str> {
    let pdf = pdf_parse::read(data, MAX_PAGES, password).map_err(|error| match error {
        PdfError::NotPdf => "PDF 문서가 아닙니다.",
        PdfError::Password => NEEDS_PASSWORD,
        PdfError::NoCopying => NEEDS_OWNER,
        PdfError::Protected => "암호가 아닌 방법(인증서 등)으로 잠근 PDF는 변환할 수 없습니다.",
        PdfError::Damaged => "PDF가 손상되어 쪽을 찾을 수 없습니다.",
    })?;
    let mut flow = Flow::default();
    flow.losses.insert(LOST_FORMS);
    for (index, page) in pdf.pages.iter().enumerate() {
        let drawn = Drawn { data, password, page: index as u32, held: std::cell::OnceCell::new() };
        let mut blocks = page_blocks(&mut flow, page, &pdf.fonts, &drawn);
        let setup = page_setup(page);
        match flow.sections.last_mut().filter(|last| (last.page.width - setup.width).abs() < 300 && (last.page.height - setup.height).abs() < 300) {
            Some(last) => {
                match blocks.first_mut() {
                    Some(Block::Paragraph(first)) => first.page_break = true,
                    _ => blocks.insert(0, Block::Paragraph(page_break_paragraph())),
                }
                last.blocks.append(&mut blocks);
            }
            None => flow.sections.push(FlowSection { page: setup, blocks, ..FlowSection::default() }),
        }
    }
    Ok(flow)
}

/// A page drawn by Windows, once, when a picture must be taken out of it.
struct Drawn<'a> {
    data: &'a [u8],
    password: &'a str,
    page: u32,
    held: std::cell::OnceCell<Option<Pixels>>,
}

const DRAWN_DPI: u32 = 200;

impl Drawn<'_> {
    fn pixels(&self) -> Option<&Pixels> {
        self.held.get_or_init(|| {
            let (data, password, page) = (self.data, self.password, self.page);
            std::thread::scope(|scope| scope.spawn(move || {
                let mut drawn = None;
                let done = raster::render_locked_pages(data, password, page..page + 1, DRAWN_DPI, |page| {
                    let bgra = page.bgrx.chunks_exact(4).flat_map(|pixel| [pixel[0], pixel[1], pixel[2], 255]).collect();
                    drawn = Some(Pixels { width: page.width, height: page.height, bgra });
                    std::ops::ControlFlow::Continue(())
                });
                drawn.filter(|_| done.is_ok())
            }).join().ok().flatten())
        }).as_ref()
    }

    /// The part of the page a picture covers, as a PNG.
    fn part(&self, page: &Page, place: &Placed) -> Option<Vec<u8>> {
        let whole = self.pixels()?;
        let across = f64::from(whole.width) / page.width;
        let down = f64::from(whole.height) / page.height;
        let (left, top) = ((place.left * across) as u32, (place.top * down) as u32);
        let right = ((place.right * across).ceil() as u32).min(whole.width);
        let bottom = ((place.bottom * down).ceil() as u32).min(whole.height);
        if right <= left || bottom <= top {
            return None;
        }
        let rgb: Vec<u8> = (top..bottom).flat_map(|row| (left..right).flat_map(move |column| {
            let at = (row as usize * whole.width as usize + column as usize) * 4;
            [whole.bgra[at + 2], whole.bgra[at + 1], whole.bgra[at]]
        })).collect();
        images::encode_png(right - left, bottom - top, png::ColorType::Rgb, &rgb)
    }
}

fn page_setup(page: &Page) -> PageSetup {
    let (mut left, mut right, mut top, mut bottom) = (page.width, 0.0f64, page.height, 0.0f64);
    let boxes = page.glyphs.iter().map(|glyph| (glyph.x, glyph.x + glyph.width, glyph.y - glyph.size * 0.85, glyph.y + glyph.size * 0.2))
        .chain(page.pictures.iter().map(|picture| (picture.left, picture.right, picture.top, picture.bottom)));
    for (from, to, above, below) in boxes {
        (left, right, top, bottom) = (left.min(from), right.max(to), top.min(above), bottom.max(below));
    }
    let side = |room: f64, whole: f64| room.clamp(whole * 0.03, whole * 0.2);
    let (left, right) = (side(left, page.width), side(page.width - right, page.width));
    // Room is left at the foot so a little taller line does not push the last one over.
    let (top, bottom) = (side(top, page.height), (side(page.height - bottom, page.height) - 12.0).max(page.height * 0.02));
    PageSetup {
        width: unit(page.width), height: unit(page.height), left: unit(left), right: unit(right), top: unit(top), bottom: unit(bottom),
        header: unit(top), footer: unit(bottom), columns: 1, column_gap: 0,
    }
}

// ---- lines of text ----

/// Letters that stand together: a line, or the part of one in a column.
#[derive(Clone, Debug)]
struct Piece {
    glyphs: Vec<Glyph>,
    left: f64,
    right: f64,
    /// The baseline and the tallest letter.
    base: f64,
    size: f64,
}

impl Piece {
    fn of(glyphs: Vec<Glyph>) -> Self {
        let shown = || glyphs.iter().filter(|glyph| !glyph.text.trim().is_empty());
        let left = shown().map(|glyph| glyph.x).fold(f64::MAX, f64::min);
        let right = shown().map(|glyph| glyph.x + glyph.width).fold(f64::MIN, f64::max);
        let size = shown().map(|glyph| glyph.size).fold(0.0, f64::max);
        let base = shown().find(|glyph| glyph.size > size * 0.9).map_or(0.0, |glyph| glyph.y);
        Self { left, right, base, size, glyphs }
    }

    fn top(&self) -> f64 {
        self.base - self.size * 0.85
    }

    fn bottom(&self) -> f64 {
        self.base + self.size * 0.2
    }
}

/// Glyphs in lines, each cut where the gap is wider than words leave.
fn pieces(glyphs: &[&Glyph]) -> Vec<Piece> {
    let mut sorted: Vec<&Glyph> = glyphs.to_vec();
    sorted.sort_by(|one, other| one.y.total_cmp(&other.y).then(one.x.total_cmp(&other.x)));
    let mut lines: Vec<Vec<Glyph>> = Vec::new();
    let mut base = f64::MIN;
    let mut size = 0.0f64;
    for glyph in sorted {
        // A raised note mark stands a little above its line.
        if (glyph.y - base).abs() > size.max(glyph.size) * 0.45 || lines.is_empty() {
            lines.push(Vec::new());
            (base, size) = (glyph.y, glyph.size);
        }
        if glyph.size > size {
            (base, size) = (glyph.y, glyph.size);
        }
        lines.last_mut().expect("just added").push(glyph.clone());
    }
    let mut found = Vec::new();
    for mut line in lines {
        line.sort_by(|one, other| one.x.total_cmp(&other.x));
        // A letter drawn twice to look bold is one letter.
        line.dedup_by(|next, known| next.text == known.text && (next.x - known.x).abs() < known.size * 0.08 && !next.text.trim().is_empty());
        let mut part: Vec<Glyph> = Vec::new();
        let mut end = f64::MIN;
        for glyph in line {
            let empty = glyph.text.trim().is_empty();
            if !part.is_empty() && !empty && glyph.x - end > glyph.size * 1.8 {
                found.push(Piece::of(std::mem::take(&mut part)));
            }
            if !empty {
                end = glyph.x + glyph.width;
            }
            if !empty || !part.is_empty() {
                part.push(glyph);
            }
        }
        if part.iter().any(|glyph| !glyph.text.trim().is_empty()) {
            found.push(Piece::of(part));
        }
    }
    found.retain(|piece| piece.size > 0.0);
    found
}

fn look(glyph: &Glyph, fonts: &[FontLook], base: f64, size: f64) -> TextLook {
    let font = fonts.get(glyph.font).cloned().unwrap_or_default();
    let name = if font.name.is_empty() { TextLook::default().font } else { font.name };
    let raised = glyph.size < size * 0.8 && base - glyph.y > size * 0.2;
    TextLook {
        latin_font: name.clone(), font: name, size: (((if raised { size } else { glyph.size }) * 2.0).round() * 50.0).clamp(100.0, 40_000.0) as i32,
        bold: font.bold, italic: font.italic, color: glyph.color, superscript: raised, ..TextLook::default()
    }
}

/// The letters of a piece, with the spaces its gaps show where the PDF has none.
fn piece_inlines(piece: &Piece, fonts: &[FontLook], under: &[Shape], inlines: &mut Vec<Inline>) {
    let mut end: Option<f64> = None;
    let underlined = |glyph: &Glyph| under.iter().any(|line| {
        line.left <= glyph.x + glyph.width * 0.5 && line.right >= glyph.x + glyph.width * 0.5 && line.top > glyph.y && line.top < glyph.y + glyph.size * 0.3
    });
    for glyph in &piece.glyphs {
        let mut own = look(glyph, fonts, piece.base, piece.size);
        if underlined(glyph) {
            own.underline = Underline::Single;
        }
        let spaced = glyph.text.starts_with(' ') || matches!(inlines.last(), Some(Inline::Text(text, _)) if text.ends_with(' '));
        if end.is_some_and(|end| glyph.x - end > glyph.size * 0.18) && !spaced {
            push_text(inlines, " ", own.clone());
        }
        push_text(inlines, &glyph.text, own);
        end = Some(glyph.x + glyph.width.max(0.0));
    }
}

// ---- paragraphs ----

/// Whether a line starts an item: "1.", "가)", "○", "-".
fn starts_item(text: &str) -> bool {
    let text = text.trim_start();
    let Some(first) = text.chars().next() else { return false };
    if matches!(first, '•' | '●' | '○' | '■' | '□' | '◆' | '◇' | '▶' | '▷' | '※' | '-' | '–' | '·' | '▪' | '◦' | '☞' | '❍' | '✓' | '*') || ('①'..='⑳').contains(&first) || ('㉠'..='㉭').contains(&first) {
        return true;
    }
    let mark: String = text.trim_start_matches('(').chars().take_while(|letter| letter.is_alphanumeric()).collect();
    let count = mark.chars().count();
    let after = text.trim_start_matches('(').chars().nth(count);
    matches!(after, Some('.' | ')')) && (mark.chars().all(|letter| letter.is_ascii_digit()) && count <= 3 || count == 1)
        && text.trim_start_matches('(').chars().nth(count + 1).is_none_or(|letter| !letter.is_ascii_digit())
}

struct Region {
    left: f64,
    right: f64,
}

/// Joins the lines of one column into paragraphs. `last` is where what stands above ends.
fn paragraphs(lines: &[Piece], region: &Region, fonts: &[FontLook], under: &[Shape], last: Option<f64>) -> Vec<(f64, f64, FlowParagraph)> {
    let mut groups: Vec<Vec<&Piece>> = Vec::new();
    let steps: Vec<f64> = lines.windows(2).map(|pair| (pair[1].base - pair[0].base) / pair[0].size.max(1.0)).filter(|step| *step > 0.5 && *step < 3.0).collect();
    let usual = {
        let mut steps = steps;
        steps.sort_by(f64::total_cmp);
        steps.get(steps.len() / 3).copied().unwrap_or(1.6)
    };
    // Where the PDF writes the space a line breaks at, a line without one breaks inside a word.
    let writes_spaces = lines.iter().filter(|line| line.glyphs.last().is_some_and(|glyph| glyph.text.ends_with(' '))).count() * 3 > lines.len();
    let text = |piece: &Piece| piece.glyphs.iter().map(|glyph| glyph.text.as_str()).collect::<String>();
    for line in lines {
        let goes_on = groups.last().and_then(|group| group.last()).is_some_and(|before| {
            let step = (line.base - before.base) / before.size.max(1.0);
            let same = (line.size - before.size).abs() < before.size * 0.12;
            let full = before.right > region.right - before.size * 2.5;
            let first = groups.last().and_then(|group| group.first()).map_or(line.left, |first| first.left);
            let in_place = line.left < before.left + before.size * 0.6 || (groups.last().is_some_and(|group| group.len() == 1) && line.left - first < before.size * 4.0);
            same && full && in_place && step > 0.5 && step < usual * 1.35 && !starts_item(&text(line))
        });
        if goes_on { groups.last_mut().expect("it goes on").push(line); } else { groups.push(vec![line]); }
    }
    let mut above = last;
    let mut out = Vec::new();
    for group in groups {
        let (first, end) = (group[0], group[group.len() - 1]);
        let size = group.iter().map(|line| line.size).fold(0.0, f64::max);
        let body_left = group.iter().skip(1).map(|line| line.left).fold(f64::MAX, f64::min).min(if group.len() == 1 { first.left } else { f64::MAX });
        let room_left = first.left - region.left;
        let room_right = region.right - first.right;
        let wide = region.right - region.left;
        let align = if group.len() > 1 {
            let centered = group.iter().all(|line| ((line.left - region.left) - (region.right - line.right)).abs() < size * 1.2) && group.iter().any(|line| line.left - region.left > size * 2.0);
            if centered { Align::Center } else { Align::Justify }
        } else if room_left > size * 1.5 && (room_left - room_right).abs() < (size * 1.5).min(wide * 0.06).max(2.0) {
            Align::Center
        } else if room_left > wide * 0.35 && room_right < size * 1.2 {
            Align::Right
        } else {
            Align::Justify
        };
        let mut style = ParagraphLook { align, ..ParagraphLook::default() };
        if align == Align::Justify {
            let first_left = (first.left - region.left).max(0.0);
            let rest = (body_left - region.left).max(0.0);
            if group.len() > 1 {
                // Hangul keeps the hanging line's edge as the paragraph's own.
                style.indent = unit(first_left - rest);
                style.left = unit(rest.min(first_left));
                if style.indent.abs() < 100 {
                    style.indent = 0;
                }
            } else {
                style.left = unit(first_left);
            }
            if style.left < 100 {
                style.left = 0;
            }
        }
        let step = if group.len() > 1 { (end.base - first.base) / (group.len() - 1) as f64 } else { (size * usual).min(size * 2.0) };
        style.line = LineSpacing::Percent(((step / size.max(1.0)) * 100.0).round().clamp(100.0, 300.0) as i32);
        if let Some(above) = above {
            // What the line itself takes above its letters is not the paragraph's.
            let own = (step - size).max(0.0);
            let gap = first.top() - above - own;
            if gap > 1.0 {
                style.before = unit(gap.min(300.0));
            }
        }
        above = Some(end.bottom());
        let mut inlines = Vec::new();
        for (index, line) in group.iter().enumerate() {
            if index > 0 {
                let before = inline_text(&inlines);
                let next = text(line);
                let (last, next) = (before.chars().last(), next.chars().next());
                if last == Some('-') && before.chars().rev().nth(1).is_some_and(|letter| letter.is_ascii_lowercase()) && next.is_some_and(|letter| letter.is_ascii_lowercase()) {
                    // A word cut at the line's end.
                    if let Some(Inline::Text(text, _)) = inlines.last_mut() {
                        text.pop();
                    }
                } else {
                    let latin = last.is_some_and(|letter| letter.is_ascii_alphanumeric() || matches!(letter, ',' | '.' | ';')) && next.is_some_and(|letter| letter.is_ascii_alphanumeric());
                    if last != Some(' ') && next != Some(' ') && (latin || !writes_spaces) {
                        let own = look(&line.glyphs[0], fonts, line.base, line.size);
                        push_text(&mut inlines, " ", own);
                    }
                }
            }
            piece_inlines(line, fonts, under, &mut inlines);
        }
        if let Some(Inline::Text(text, _)) = inlines.last_mut() {
            text.truncate(text.trim_end().len());
        }
        let letters = inlines.iter().find_map(|inline| match inline {
            Inline::Text(_, look) => Some(look.clone()),
            _ => None,
        }).unwrap_or_default();
        out.push((first.top(), end.bottom(), FlowParagraph { style, inlines, look: letters, ..FlowParagraph::default() }));
    }
    out
}

// ---- tables ----

/// A ruling line: where it runs, from where to where.
#[derive(Clone, Copy, Debug)]
struct Rule {
    at: f64,
    from: f64,
    to: f64,
    width: f64,
    color: u32,
}

#[derive(Default)]
struct Rules {
    across: Vec<Rule>,
    down: Vec<Rule>,
}

/// A line at least this long may be a table's.
const LEAST_RULE: f64 = 6.0;
const NEAR: f64 = 2.5;

fn rules(shapes: &[Shape]) -> Rules {
    let mut found = Rules::default();
    for shape in shapes {
        let (width, height) = (shape.right - shape.left, shape.bottom - shape.top);
        match shape.stroke {
            Some(line) if height <= 0.6 && width >= LEAST_RULE => found.across.push(Rule { at: shape.top, from: shape.left, to: shape.right, width: line, color: shape.color }),
            Some(line) if width <= 0.6 && height >= LEAST_RULE => found.down.push(Rule { at: shape.left, from: shape.top, to: shape.bottom, width: line, color: shape.color }),
            Some(_) => {}
            // A thin filled box is a line drawn as one.
            None if height <= 3.0 && width >= LEAST_RULE.max(height * 3.0) =>
                found.across.push(Rule { at: (shape.top + shape.bottom) / 2.0, from: shape.left, to: shape.right, width: height, color: shape.color }),
            None if width <= 3.0 && height >= LEAST_RULE.max(width * 3.0) =>
                found.down.push(Rule { at: (shape.left + shape.right) / 2.0, from: shape.top, to: shape.bottom, width, color: shape.color }),
            None => {}
        }
    }
    for list in [&mut found.across, &mut found.down] {
        list.retain(|rule| rule.color != 0xFF_FFFF);
        list.sort_by(|one, other| one.at.total_cmp(&other.at).then(one.from.total_cmp(&other.from)));
        // Pieces of one line are joined; the same line drawn twice is one.
        let mut joined: Vec<Rule> = Vec::new();
        for rule in list.drain(..) {
            let known = joined.iter_mut().rev().take(64).find(|known| (known.at - rule.at).abs() < 0.8 && rule.from <= known.to + NEAR && rule.to >= known.from - NEAR);
            match known {
                Some(known) => (known.from, known.to) = (known.from.min(rule.from), known.to.max(rule.to)),
                None => joined.push(rule),
            }
        }
        *list = joined;
    }
    found
}

struct Grid {
    left: f64,
    top: f64,
    right: f64,
    bottom: f64,
    columns: Vec<f64>,
    rows: Vec<f64>,
    across: Vec<Rule>,
    down: Vec<Rule>,
}

/// The tables the ruling lines make: lines that touch one another belong together.
fn grids(rules: &Rules) -> Vec<Grid> {
    let count = rules.across.len();
    let mut group: Vec<usize> = (0..count + rules.down.len()).collect();
    fn root(group: &mut [usize], mut index: usize) -> usize {
        while group[index] != index {
            group[index] = group[group[index]];
            index = group[index];
        }
        index
    }
    for (one, across) in rules.across.iter().enumerate() {
        for (other, down) in rules.down.iter().enumerate() {
            if down.at >= across.from - NEAR && down.at <= across.to + NEAR && across.at >= down.from - NEAR && across.at <= down.to + NEAR {
                let (one, other) = (root(&mut group, one), root(&mut group, count + other));
                group[one] = other;
            }
        }
    }
    let roots: Vec<usize> = (0..group.len()).map(|index| root(&mut group, index)).collect();
    let mut kinds = roots.clone();
    kinds.sort_unstable();
    kinds.dedup();
    let mut found = Vec::new();
    for kind in kinds {
        let across: Vec<Rule> = rules.across.iter().enumerate().filter(|(index, _)| roots[*index] == kind).map(|(_, rule)| *rule).collect();
        let down: Vec<Rule> = rules.down.iter().enumerate().filter(|(index, _)| roots[count + *index] == kind).map(|(_, rule)| *rule).collect();
        let edges = |places: Vec<f64>| {
            let mut places = places;
            places.sort_by(f64::total_cmp);
            let mut kept: Vec<f64> = Vec::new();
            for place in places {
                if kept.last().is_none_or(|last| place - last > NEAR * 1.6) { kept.push(place); }
            }
            kept
        };
        // A table open at its sides ends where its lines do.
        let ends = |list: &[Rule]| (list.iter().map(|rule| rule.from).fold(f64::MAX, f64::min), list.iter().map(|rule| rule.to).fold(f64::MIN, f64::max));
        let (from, to) = ends(&across);
        let (above, below) = ends(&down);
        let columns = edges(down.iter().map(|rule| rule.at).chain([from, to]).filter(|place| place.is_finite() && place.abs() < 1e6).collect());
        let rows = edges(across.iter().map(|rule| rule.at).chain([above, below]).filter(|place| place.is_finite() && place.abs() < 1e6).collect());
        if across.len() < 2 || down.is_empty() || columns.len() < 2 || rows.len() < 2 || (columns.len() == 2 && rows.len() == 2 && down.len() < 2) {
            continue;
        }
        found.push(Grid { left: columns[0], right: columns[columns.len() - 1], top: rows[0], bottom: rows[rows.len() - 1], columns, rows, across, down });
    }
    found
}

/// The line that covers the stretch `from`–`to` at `at`.
fn covering(rules: &[Rule], at: f64, from: f64, to: f64) -> Option<&Rule> {
    let room = ((to - from) * 0.25).min(4.0);
    rules.iter().find(|rule| (rule.at - at).abs() <= NEAR * 1.6 && rule.from <= from + room && rule.to >= to - room)
}

fn rule_edge(rule: Option<&Rule>) -> Edge {
    rule.map_or(Edge::default(), |rule| Edge::solid(((rule.width * 25.4 / 72.0 * 100.0).round() as i32).clamp(10, 500), rule.color))
}

fn ruled_table(grid: &Grid, page: &Page, fonts: &[FontLook], held: &mut [bool]) -> FlowTable {
    let (columns, rows) = (grid.columns.len() - 1, grid.rows.len() - 1);
    let mut taken = vec![false; columns * rows];
    let mut table = FlowTable {
        columns: grid.columns.windows(2).map(|pair| unit(pair[1] - pair[0])).collect(), rows: rows as u16, page_break: true, align: Align::Left, ..FlowTable::default()
    };
    for row in 0..rows {
        for column in 0..columns {
            if taken[row * columns + column] {
                continue;
            }
            // A cell goes on to the right and down until a line stops it.
            let mut right = column + 1;
            while right < columns && !taken[row * columns + right] && covering(&grid.down, grid.columns[right], grid.rows[row], grid.rows[row + 1]).is_none() {
                right += 1;
            }
            let mut bottom = row + 1;
            while bottom < rows && (column..right).all(|column| {
                !taken[bottom * columns + column] && covering(&grid.across, grid.rows[bottom], grid.columns[column], grid.columns[column + 1]).is_none()
            }) && (column + 1..right).all(|inner| covering(&grid.down, grid.columns[inner], grid.rows[bottom], grid.rows[bottom + 1]).is_none()) {
                bottom += 1;
            }
            for down in row..bottom {
                for across in column..right {
                    taken[down * columns + across] = true;
                }
            }
            let (left, top, end, low) = (grid.columns[column], grid.rows[row], grid.columns[right], grid.rows[bottom]);
            let mut inside: Vec<&Glyph> = Vec::new();
            for (index, glyph) in page.glyphs.iter().enumerate() {
                let (x, y) = (glyph.x + glyph.width / 2.0, glyph.y - glyph.size * 0.3);
                if !held[index] && x >= left - 1.0 && x <= end + 1.0 && y >= top - 1.0 && y <= low + 1.0 {
                    held[index] = true;
                    inside.push(glyph);
                }
            }
            let lines = pieces(&inside);
            let region = Region { left: left + 3.0, right: end - 3.0 };
            let mut blocks: Vec<Block> = paragraphs(&rejoined(lines.clone()), &region, fonts, &[], None).into_iter().map(|(_, _, paragraph)| Block::Paragraph(paragraph)).collect();
            let vertical = match (lines.iter().map(Piece::top).fold(f64::MAX, f64::min), lines.iter().map(Piece::bottom).fold(f64::MIN, f64::max)) {
                (above, below) if lines.is_empty() || ((above - top) - (low - below)).abs() < (low - top) * 0.2 => CellAlign::Center,
                (above, below) if above - top > low - below => CellAlign::Bottom,
                _ => CellAlign::Top,
            };
            if blocks.is_empty() {
                blocks.push(Block::Paragraph(FlowParagraph::default()));
            }
            // The smallest filled box that covers the cell is its background.
            let middle = ((left + end) / 2.0, (top + low) / 2.0);
            let fill = page.shapes.iter().filter(|shape| shape.stroke.is_none() && shape.right - shape.left > 4.0 && shape.bottom - shape.top > 4.0
                && shape.left <= middle.0 && shape.right >= middle.0 && shape.top <= middle.1 && shape.bottom >= middle.1)
                .min_by(|one, other| ((one.right - one.left) * (one.bottom - one.top)).total_cmp(&((other.right - other.left) * (other.bottom - other.top))))
                .map(|shape| shape.color).filter(|color| *color != 0xFF_FFFF);
            table.cells.push(FlowCell {
                row: row as u16, column: column as u16, row_span: (bottom - row) as u16, column_span: (right - column) as u16, height: unit(low - top),
                borders: [
                    rule_edge(covering(&grid.down, left, top, low)), rule_edge(covering(&grid.down, end, top, low)),
                    rule_edge(covering(&grid.across, top, left, end)), rule_edge(covering(&grid.across, low, left, end)),
                ],
                margins: [283, 283, 100, 100], fill, vertical, header: false, blocks,
            });
        }
    }
    // Rows a little shorter than drawn, so the taller lines of another font still fit the page.
    for cell in &mut table.cells {
        cell.height = cell.height * 95 / 100;
    }
    table
}

/// Pieces on one baseline put back into one line each.
fn rejoined(lines: Vec<Piece>) -> Vec<Piece> {
    let mut out: Vec<Piece> = Vec::new();
    for piece in lines {
        match out.last_mut().filter(|last| (last.base - piece.base).abs() < last.size.max(piece.size) * 0.45) {
            Some(last) => {
                let mut glyphs = std::mem::take(&mut last.glyphs);
                glyphs.extend(piece.glyphs);
                *last = Piece::of(glyphs);
            }
            None => out.push(piece),
        }
    }
    out
}

/// A table without ruling lines: lines in a row whose pieces start at the same places.
fn plain_table(lines: &[Vec<Piece>], region: &Region, fonts: &[FontLook]) -> Option<FlowTable> {
    let mut starts: Vec<(f64, f64)> = Vec::new();
    for piece in lines.iter().flatten() {
        match starts.iter_mut().find(|(left, right)| piece.left < *right && piece.right > *left) {
            Some((left, right)) => (*left, *right) = (left.min(piece.left), right.max(piece.right)),
            None => starts.push((piece.left, piece.right)),
        }
    }
    // Columns that came to overlap while they grew are one.
    starts.sort_by(|one, other| one.0.total_cmp(&other.0));
    let mut columns: Vec<(f64, f64)> = Vec::new();
    for (left, right) in starts {
        match columns.last_mut().filter(|last| left < last.1) {
            Some(last) => last.1 = last.1.max(right),
            None => columns.push((left, right)),
        }
    }
    let filled = lines.iter().map(Vec::len).sum::<usize>();
    if columns.len() < 2 || columns.len() > 30 || filled * 10 < columns.len() * lines.len() * 6 {
        return None;
    }
    let mut edges = vec![columns[0].0 - 3.0];
    edges.extend(columns.windows(2).map(|pair| (pair[0].1 + pair[1].0) / 2.0));
    edges.push((columns[columns.len() - 1].1 + 3.0).max(edges[edges.len() - 1] + 10.0).min(region.right.max(columns[columns.len() - 1].1) + 3.0));
    let mut table = FlowTable {
        columns: edges.windows(2).map(|pair| unit(pair[1] - pair[0]).max(300)).collect(), rows: lines.len() as u16, page_break: true, align: Align::Left, ..FlowTable::default()
    };
    for (row, line) in lines.iter().enumerate() {
        let below = lines.get(row + 1).and_then(|next| next.first()).map(|next| next.base);
        let height = below.map_or(line[0].size * 1.5, |below| below - line[0].base);
        for column in 0..columns.len() {
            let inside: Vec<Piece> = line.iter().filter(|piece| piece.left < edges[column + 1] && piece.right > edges[column] && (piece.left + piece.right) / 2.0 >= edges[column]
                && (piece.left + piece.right) / 2.0 < edges[column + 1]).cloned().collect();
            let column_region = Region { left: columns[column].0, right: columns[column].1 };
            let mut blocks: Vec<Block> = paragraphs(&rejoined(inside), &column_region, fonts, &[], None).into_iter().map(|(_, _, paragraph)| Block::Paragraph(paragraph)).collect();
            if blocks.is_empty() {
                blocks.push(Block::Paragraph(FlowParagraph::default()));
            }
            table.cells.push(FlowCell {
                row: row as u16, column: column as u16, row_span: 1, column_span: 1, height: unit(height * 0.95), margins: [141, 141, 0, 0], vertical: CellAlign::Center,
                blocks, ..FlowCell::default()
            });
        }
    }
    Some(table)
}

// ---- a page ----

fn page_blocks(flow: &mut Flow, page: &Page, fonts: &[FontLook], drawn: &Drawn<'_>) -> Vec<Block> {
    let letters = page.glyphs.iter().filter(|glyph| !glyph.text.trim().is_empty()).count();
    if letters == 0 && (!page.pictures.is_empty() || !page.curves.is_empty()) {
        return scanned_page(flow, page, drawn);
    }
    let setup = page_setup(page);
    let (body_left, body_right) = (f64::from(setup.left) / 100.0, page.width - f64::from(setup.right) / 100.0);
    let mut held = vec![false; page.glyphs.len()];
    let drawings = drawings(flow, page, drawn, &mut held);
    let inside = |left: f64, right: f64, top: f64, bottom: f64| drawings.iter().any(|(area, _)| {
        left >= area.left - 1.0 && right <= area.right + 1.0 && top >= area.top - 1.0 && bottom <= area.bottom + 1.0
    });
    // What a drawing shows is in its picture.
    let shapes: Vec<Shape> = page.shapes.iter().filter(|shape| !inside(shape.left, shape.right, shape.top, shape.bottom)).copied().collect();
    let ruling = rules(&shapes);
    // Every block with where it begins and ends down the page, and which column it is in.
    let mut placed: Vec<(usize, f64, f64, Block)> = Vec::new();
    let mut tables = Vec::new();
    for grid in grids(&ruling) {
        // A frame around the whole page is not a table, nor is one with nothing in it.
        let around = grid.right - grid.left > page.width * 0.85 && grid.bottom - grid.top > page.height * 0.8 && grid.columns.len() == 2 && grid.rows.len() == 2;
        let holds = page.glyphs.iter().zip(&held).any(|(glyph, held)| !held && glyph.x > grid.left && glyph.x < grid.right && glyph.y > grid.top && glyph.y < grid.bottom + 1.0);
        if around || !holds || grid.columns.len() > 200 || grid.rows.len() > 2000 {
            continue;
        }
        let mut table = ruled_table(&grid, page, fonts, &mut held);
        let (left, right) = (grid.left - body_left, body_right - grid.right);
        if left > 10.0 && (left - right).abs() < 12.0 {
            table.align = Align::Center;
        } else if left > 40.0 && right < 12.0 {
            table.align = Align::Right;
        }
        tables.push((grid.left, grid.right, grid.top, grid.bottom, table));
    }
    let rest: Vec<&Glyph> = page.glyphs.iter().enumerate().filter(|(index, _)| !held[*index]).map(|(_, glyph)| glyph).collect();
    let lines = pieces(&rest);
    let gutter = gutter(&lines, body_left, body_right);
    let under: Vec<Shape> = ruling.across.iter().map(|rule| Shape { left: rule.from, right: rule.to, top: rule.at, bottom: rule.at, color: rule.color, stroke: Some(rule.width) }).collect();

    let picture_blocks: Vec<(f64, f64, f64, f64, FlowPicture)> = page.pictures.iter().filter(|picture| {
        !inside(picture.left, picture.right, picture.top, picture.bottom)
    }).map(|picture| (picture, None)).chain(drawings.iter().map(|(area, png)| (area, Some(png)))).filter_map(|(picture, png)| {
        // A picture the size of the page under its text is the page's background.
        if (picture.right - picture.left) * (picture.bottom - picture.top) > page.width * page.height * 0.9 && letters > 0 {
            return None;
        }
        let (data, extension) = match (png, &picture.jpeg) {
            (Some(png), _) => (png.clone(), "png"),
            (None, Some(jpeg)) => (jpeg.clone(), "jpg"),
            (None, None) => (drawn.part(page, picture)?, "png"),
        };
        let image = flow.add_image(data, extension);
        let (width, height) = (picture.right - picture.left, picture.bottom - picture.top);
        let scale = ((body_right - body_left) / width).min(1.0);
        Some((picture.left, picture.right, picture.top, picture.bottom, FlowPicture { image, width: unit(width * scale), height: unit(height * scale), ..FlowPicture::default() }))
    }).collect();

    // Two columns are read one after the other; what spans both parts them into bands.
    let columns: Vec<Region> = match gutter {
        Some((left, right)) => vec![Region { left: body_left, right: left }, Region { left: right, right: body_right }],
        None => vec![Region { left: body_left, right: body_right }],
    };
    let column_of = |left: f64, right: f64| match gutter {
        Some((end, _)) if right <= end + 4.0 => 0usize,
        Some((_, start)) if left >= start - 4.0 => 1,
        Some(_) => 2,
        None => 0,
    };
    for (left, right, top, bottom, table) in tables {
        placed.push((column_of(left, right), top, bottom, Block::Table(table)));
    }
    for (left, right, top, bottom, picture) in picture_blocks {
        let middle = (left + right) / 2.0 - (body_left + body_right) / 2.0;
        let align = if left - body_left < 12.0 { Align::Left } else if middle.abs() < 20.0 { Align::Center } else if body_right - right < 12.0 { Align::Right } else { Align::Left };
        placed.push((column_of(left, right), top, bottom, Block::Paragraph(FlowParagraph {
            style: ParagraphLook { align, line: LineSpacing::Percent(100), ..ParagraphLook::default() }, inlines: vec![Inline::Picture(picture)], ..FlowParagraph::default()
        })));
    }
    for column in 0..if gutter.is_some() { 3 } else { 1 } {
        let region = columns.get(column).unwrap_or(&columns[0]);
        let whole = Region { left: body_left, right: body_right };
        let region = if column == 2 { &whole } else { region };
        let own: Vec<Piece> = lines.iter().filter(|piece| column_of(piece.left, piece.right) == column).cloned().collect();
        // Text between two tables or pictures is gathered by itself.
        let mut stops: Vec<f64> = placed.iter().map(|(_, top, bottom, _)| (top + bottom) / 2.0).collect();
        stops.sort_by(f64::total_cmp);
        let mut bands: Vec<(usize, Vec<Piece>)> = Vec::new();
        for piece in own {
            let band = stops.partition_point(|stop| *stop < piece.base);
            match bands.last_mut().filter(|(known, _)| *known == band) {
                Some((_, pieces)) => pieces.push(piece),
                None => bands.push((band, vec![piece])),
            }
        }
        for (_, pieces) in bands {
            for (top, bottom, block) in text_blocks(pieces, region, fonts, &under) {
                placed.push((column, top, bottom, block));
            }
        }
    }
    if gutter.is_none() {
        placed.sort_by(|one, other| one.1.total_cmp(&other.1));
        return placed.into_iter().map(|(_, _, _, block)| block).collect();
    }
    // What spans both columns ends the columns above it.
    let mut wide: Vec<f64> = placed.iter().filter(|(column, ..)| *column == 2).map(|(_, top, ..)| *top).collect();
    wide.sort_by(f64::total_cmp);
    placed.sort_by(|one, other| {
        let key = |(column, top, ..): &(usize, f64, f64, Block)| {
            let band = wide.partition_point(|stop| stop <= top);
            (band, if *column == 2 { 0 } else { column + 1 })
        };
        key(one).cmp(&key(other)).then(one.1.total_cmp(&other.1))
    });
    placed.into_iter().map(|(_, _, _, block)| block).collect()
}

/// The drawings made of curves and slanted lines, each where it lies and as a PNG of that part of
/// the page. The letters in them are marked as `held`.
fn drawings(flow: &mut Flow, page: &Page, drawn: &Drawn<'_>, held: &mut [bool]) -> Vec<(Placed, Vec<u8>)> {
    let areas = drawn_areas(page);
    let mut found = Vec::new();
    for area in areas {
        let inside: Vec<usize> = page.glyphs.iter().enumerate().filter(|(_, glyph)| {
            let (x, y) = (glyph.x + glyph.width / 2.0, glyph.y - glyph.size * 0.3);
            x >= area.left && x <= area.right && y >= area.top && y <= area.bottom
        }).map(|(index, _)| index).collect();
        let letters = inside.iter().filter(|index| !page.glyphs[**index].text.trim().is_empty()).count();
        // A curved frame or a background with running text over it: the text is worth more.
        let whole = (area.right - area.left) * (area.bottom - area.top) > page.width * page.height * 0.9;
        if letters > 30 + area.paths * 4 || (whole && letters > 0) {
            flow.losses.insert(LOST_DRAWINGS);
            continue;
        }
        let place = Placed { left: area.left, top: area.top, right: area.right, bottom: area.bottom, jpeg: None };
        let Some(png) = drawn.part(page, &place) else {
            flow.losses.insert(LOST_DRAWINGS);
            continue;
        };
        for index in inside {
            held[index] = true;
        }
        found.push((place, png));
    }
    found
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct Area {
    left: f64,
    top: f64,
    right: f64,
    bottom: f64,
    /// How many curves and slanted lines make it.
    paths: usize,
}

impl Area {
    fn touches(&self, other: &Area, near: f64) -> bool {
        self.left <= other.right + near && self.right >= other.left - near && self.top <= other.bottom + near && self.bottom >= other.top - near
    }

    fn join(&mut self, other: &Area) {
        (self.left, self.top) = (self.left.min(other.left), self.top.min(other.top));
        (self.right, self.bottom) = (self.right.max(other.right), self.bottom.max(other.bottom));
        self.paths += other.paths;
    }
}

/// Where the page's curves and slanted lines lie, those near one another as one drawing, with the
/// straight lines, boxes and short labels that belong to it.
fn drawn_areas(page: &Page) -> Vec<Area> {
    // Curves this near belong together, in points.
    const TOGETHER: f64 = 8.0;
    let mut areas: Vec<Area> = Vec::new();
    for curve in &page.curves {
        let mut area = Area { left: curve.left, top: curve.top, right: curve.right, bottom: curve.bottom, paths: 1 };
        while let Some(at) = areas.iter().position(|known| known.touches(&area, TOGETHER)) {
            area.join(&areas.swap_remove(at));
        }
        areas.push(area);
    }
    let tables = grids(&rules(&page.shapes));
    let count = |left: f64, right: f64, top: f64, bottom: f64| page.glyphs.iter()
        .filter(|glyph| !glyph.text.trim().is_empty() && glyph.x > left && glyph.x < right && glyph.y > top && glyph.y < bottom + 1.0).count();
    // A slanted line through a cell belongs to its table; and what is this small is a mark, not a drawing.
    areas.retain(|area| {
        let (middle, level) = ((area.left + area.right) / 2.0, (area.top + area.bottom) / 2.0);
        let crossing = area.paths <= 6 && tables.iter().any(|grid| {
            middle > grid.left && middle < grid.right && level > grid.top && level < grid.bottom && count(grid.left, grid.right, grid.top, grid.bottom) > 10
        });
        !crossing && (area.right - area.left > 10.0 || area.bottom - area.top > 10.0)
    });
    // Axes, bars and frames touching a drawing are part of it, but not the page's own frames.
    let straight: Vec<Area> = page.shapes.iter().filter(|shape| {
        shape.color != 0xFF_FFFF && shape.right - shape.left < page.width * 0.8 && shape.bottom - shape.top < page.height * 0.6
    }).map(|shape| Area { left: shape.left, top: shape.top, right: shape.right, bottom: shape.bottom, paths: 0 }).collect();
    let mut taken = vec![false; straight.len()];
    for _ in 0..16 {
        let mut grew = false;
        for (shape, taken) in straight.iter().zip(&mut taken).filter(|(_, taken)| !**taken) {
            if let Some(area) = areas.iter_mut().find(|area| area.touches(shape, 3.0)) {
                area.join(shape);
                (*taken, grew) = (true, true);
            }
        }
        if !grew {
            break;
        }
    }
    // Short words beside it, as the numbers along an axis.
    let glyphs: Vec<&Glyph> = page.glyphs.iter().collect();
    let labels: Vec<Area> = if areas.is_empty() { Vec::new() } else {
        pieces(&glyphs).iter().filter(|piece| piece.glyphs.iter().map(|glyph| glyph.text.chars().count()).sum::<usize>() <= 20)
            .map(|piece| Area { left: piece.left, top: piece.top(), right: piece.right, bottom: piece.bottom(), paths: 0 }).collect()
    };
    for area in areas.iter_mut().filter(|area| area.paths > 1) {
        let body = *area;
        for label in labels.iter().filter(|label| body.touches(label, 6.0) && label.right - label.left < (body.right - body.left) * 0.5) {
            area.join(label);
        }
    }
    // Grown, two drawings may have met.
    let mut whole: Vec<Area> = Vec::new();
    for mut area in areas {
        while let Some(at) = whole.iter().position(|known| known.touches(&area, 0.0)) {
            area.join(&whole.swap_remove(at));
        }
        whole.push(area);
    }
    // Room for the width of the lines.
    for area in &mut whole {
        (area.left, area.top) = ((area.left - 2.0).max(0.0), (area.top - 2.0).max(0.0));
        (area.right, area.bottom) = ((area.right + 2.0).min(page.width), (area.bottom + 2.0).min(page.height));
    }
    whole
}

/// The empty strip between two columns of text, when the page has two.
fn gutter(lines: &[Piece], left: f64, right: f64) -> Option<(f64, f64)> {
    let middle = (left + right) / 2.0;
    let spanning = lines.iter().filter(|piece| piece.left < middle - 5.0 && piece.right > middle + 5.0).count();
    let (on_left, on_right): (Vec<&Piece>, Vec<&Piece>) = lines.iter().filter(|piece| piece.right <= middle + 5.0 || piece.left >= middle - 5.0).partition(|piece| piece.right <= middle + 5.0);
    let wide = |list: &[&Piece]| list.iter().filter(|piece| piece.right - piece.left > (right - left) * 0.3).count();
    // Both sides must be running text, not a table's short cells.
    if on_left.len() < 6 || on_right.len() < 6 || spanning * 3 > lines.len() || wide(&on_left) * 2 < on_left.len() || wide(&on_right) * 2 < on_right.len() {
        return None;
    }
    let end = on_left.iter().map(|piece| piece.right).fold(f64::MIN, f64::max);
    let start = on_right.iter().map(|piece| piece.left).fold(f64::MAX, f64::min);
    (start - end > 6.0).then_some((end, start))
}

/// Paragraphs, and tables where several lines in a row have their pieces in columns.
fn text_blocks(pieces: Vec<Piece>, region: &Region, fonts: &[FontLook], under: &[Shape]) -> Vec<(f64, f64, Block)> {
    let mut rows: Vec<Vec<Piece>> = Vec::new();
    for piece in pieces {
        match rows.last_mut().filter(|row| (row[0].base - piece.base).abs() < row[0].size.max(piece.size) * 0.45) {
            Some(row) => row.push(piece),
            None => rows.push(vec![piece]),
        }
    }
    let mut out = Vec::new();
    let mut plain: Vec<Piece> = Vec::new();
    let mut at = 0;
    let mut last: Option<f64> = None;
    while at < rows.len() {
        let mut end = at;
        while end < rows.len() && rows[end].len() > 1 && (end == at || rows[end][0].base - rows[end - 1][0].base < rows[end][0].size * 3.5) {
            end += 1;
        }
        let table = if end - at >= 3 { plain_table(&rows[at..end], region, fonts) } else { None };
        if let Some(table) = table {
            for (top, bottom, paragraph) in paragraphs(&std::mem::take(&mut plain), region, fonts, under, last) {
                last = Some(bottom);
                out.push((top, bottom, Block::Paragraph(paragraph)));
            }
            let (top, bottom) = (rows[at][0].top(), rows[end - 1][0].bottom());
            out.push((top, bottom, Block::Table(table)));
            last = Some(bottom);
            at = end;
            continue;
        }
        // Two pieces on a line by themselves: a tab or a wide gap between them.
        plain.extend(rejoined(rows[at].clone()));
        at += 1;
    }
    for (top, bottom, paragraph) in paragraphs(&plain, region, fonts, under, last) {
        out.push((top, bottom, Block::Paragraph(paragraph)));
    }
    out
}

// ---- pages and pictures read by eye ----

/// A page without letters: what Windows reads in it, then the page as a picture.
fn scanned_page(flow: &mut Flow, page: &Page, drawn: &Drawn<'_>) -> Vec<Block> {
    let mut blocks = Vec::new();
    let Some(pixels) = drawn.pixels() else {
        flow.losses.insert(UNREAD_PAGES);
        return blocks;
    };
    match images::recognize(pixels) {
        Ok(lines) if !lines.is_empty() => {
            flow.losses.insert(READ_PAGES);
            blocks = recognized(&lines, f64::from(pixels.width), page.width);
        }
        _ => { flow.losses.insert(UNREAD_PAGES); }
    }
    let whole = Placed { left: 0.0, top: 0.0, right: page.width, bottom: page.height, jpeg: None };
    let only = match page.pictures.as_slice() {
        [Placed { jpeg: Some(jpeg), .. }] => Some((jpeg.clone(), "jpg")),
        _ => drawn.part(page, &whole).map(|png| (png, "png")),
    };
    if let Some((data, extension)) = only {
        let setup = page_setup(page);
        let room = (f64::from(setup.text_width()) / 100.0, (page.height - f64::from(setup.top + setup.bottom) / 100.0) * 0.9);
        let scale = (room.0 / page.width).min(room.1 / page.height).min(1.0);
        let image = flow.add_image(data, extension);
        blocks.push(Block::Paragraph(FlowParagraph {
            style: ParagraphLook { align: Align::Center, line: LineSpacing::Percent(100), ..ParagraphLook::default() },
            inlines: vec![Inline::Picture(FlowPicture { image, width: unit(page.width * scale), height: unit(page.height * scale), ..FlowPicture::default() })],
            ..FlowParagraph::default()
        }));
    }
    blocks
}

/// Lines Windows read, joined into paragraphs. `whole` is the picture's width in pixels and
/// `points` its width on the page.
fn recognized(lines: &[ReadLine], whole: f64, points: f64) -> Vec<Block> {
    let scale = points / whole.max(1.0);
    let mut rows: Vec<Piece> = lines.iter().filter_map(|line| {
        let text = images::line_text(line);
        let left = line.iter().map(|word| f64::from(word.x)).fold(f64::MAX, f64::min) * scale;
        let right = line.iter().map(|word| f64::from(word.x + word.width)).fold(f64::MIN, f64::max) * scale;
        let bottom = line.iter().map(|word| f64::from(word.y + word.height)).fold(f64::MIN, f64::max) * scale;
        let mut heights: Vec<f64> = line.iter().map(|word| f64::from(word.height) * scale).collect();
        heights.sort_by(f64::total_cmp);
        // Letters fill about nine tenths of their size.
        let size = (heights.last()? / 0.9).clamp(4.0, 200.0);
        let glyph = Glyph { text, x: left, y: bottom - size * 0.12, width: right - left, size, font: usize::MAX, color: 0 };
        Some(Piece::of(vec![glyph]))
    }).filter(|piece| piece.size > 0.0).collect();
    rows.sort_by(|one, other| one.base.total_cmp(&other.base).then(one.left.total_cmp(&other.left)));
    // Lines of one size in truth differ a little as read.
    let mut sizes: Vec<f64> = rows.iter().map(|row| row.size).collect();
    sizes.sort_by(f64::total_cmp);
    if let Some(usual) = sizes.get(sizes.len() / 2).copied() {
        for row in rows.iter_mut().filter(|row| (row.size - usual).abs() < usual * 0.25) {
            row.size = usual;
            row.glyphs[0].size = usual;
        }
    }
    let region = Region { left: rows.iter().map(|row| row.left).fold(f64::MAX, f64::min), right: rows.iter().map(|row| row.right).fold(f64::MIN, f64::max) };
    paragraphs(&rejoined(rows), &region, &[], &[], None).into_iter().map(|(_, _, mut paragraph)| {
        paragraph.style.before = paragraph.style.before.min(3000);
        Block::Paragraph(paragraph)
    }).collect()
}

/// 그림을 오피스 문서로 변환하기: each picture's text, then the picture itself.
pub fn read_pictures(pictures: &[Vec<u8>]) -> Result<Flow, &'static str> {
    let mut flow = Flow::default();
    let page = PageSetup::default();
    let room = (page.text_width(), page.height - page.top - page.bottom);
    let mut blocks: Vec<Block> = Vec::new();
    for data in pictures {
        let pixels = images::decode(data).ok_or("그림 파일을 읽을 수 없습니다.")?;
        let lines = images::recognize(&pixels)?;
        if lines.is_empty() {
            flow.losses.insert("글자를 찾지 못한 그림은 그림만 넣었습니다");
        } else {
            flow.losses.insert("Windows 글자 인식으로 읽어 잘못 읽은 글자가 있을 수 있습니다");
        }
        let mut own = recognized(&lines, f64::from(pixels.width), f64::from(page.width) / 100.0);
        let (width, height) = natural_size((pixels.width, pixels.height), room.0);
        let scale = (f64::from(room.1) * 0.9 / f64::from(height.max(1))).min(1.0);
        let extension = image_extension(data).unwrap_or("png");
        // A web picture is kept in a form every Hangul opens.
        let (data, extension) = if extension == "webp" { (images::to_png(data, extension).ok_or("그림 파일을 읽을 수 없습니다.")?, "png") } else { (data.clone(), extension) };
        let image = flow.add_image(data, extension);
        own.push(Block::Paragraph(FlowParagraph {
            inlines: vec![Inline::Picture(FlowPicture {
                image, width: (f64::from(width) * scale) as i32, height: (f64::from(height) * scale) as i32, ..FlowPicture::default()
            })],
            ..FlowParagraph::default()
        }));
        if !blocks.is_empty() {
            if let Some(Block::Paragraph(first)) = own.first_mut() {
                first.page_break = true;
            }
        }
        blocks.append(&mut own);
    }
    flow.sections.push(FlowSection { page, blocks, ..FlowSection::default() });
    Ok(flow)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn shape(left: f64, top: f64, right: f64, bottom: f64) -> Shape {
        Shape { left, top, right, bottom, color: 0, stroke: Some(1.0) }
    }

    fn word(text: &str, x: f64, y: f64) -> Glyph {
        Glyph { text: text.into(), x, y, width: 5.0 * text.len() as f64, size: 10.0, font: 0, color: 0 }
    }

    #[test]
    fn a_chart_takes_its_axes_and_labels_and_leaves_the_text() {
        let page = Page {
            width: 595.0, height: 842.0,
            // A line chart: two slanted strokes, two axes; a number beside it and a sentence far below.
            curves: vec![shape(100.0, 200.0, 150.0, 240.0), shape(150.0, 180.0, 200.0, 200.0)],
            shapes: vec![shape(98.0, 170.0, 98.0, 260.0), shape(98.0, 260.0, 220.0, 260.0)],
            glyphs: vec![word("10", 84.0, 200.0), word("text of the page", 60.0, 500.0)], ..Page::default()
        };
        let areas = drawn_areas(&page);
        assert_eq!(areas.len(), 1);
        let area = areas[0];
        assert!(area.left < 84.0 && area.top <= 170.0 && area.right > 219.0 && area.bottom > 260.0 && area.bottom < 300.0, "{area:?}");
        let small = Page { width: 595.0, height: 842.0, curves: vec![shape(50.0, 50.0, 55.0, 55.0)], ..Page::default() };
        assert!(drawn_areas(&small).is_empty(), "a round bullet");
    }
}
