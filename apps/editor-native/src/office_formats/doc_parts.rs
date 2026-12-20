//! The tables of a Word 97-2003 document: where its text, property changes, styles, fonts, lists,
//! notes and drawings lie in its streams (MS-DOC, MS-ODRAW).
use std::collections::HashMap;
use std::ops::Range;

use super::codepage;
use super::flow::*;
use super::hwpx_read::readable_bullet;
use super::rtf_write::format_of_kind;

/// More than any real document's letters; a broken file may say anything.
const MOST: usize = 64 * 1024 * 1024;

// ---- numbers in the file ----

pub fn short(data: &[u8], at: usize) -> Option<u16> {
    Some(u16::from_le_bytes(data.get(at..at.checked_add(2)?)?.try_into().ok()?))
}

pub fn signed(data: &[u8], at: usize) -> Option<i32> {
    short(data, at).map(|value| i32::from(value as i16))
}

pub fn long(data: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_le_bytes(data.get(at..at.checked_add(4)?)?.try_into().ok()?))
}

/// UTF-16 letters with their count before them, and where what follows begins.
fn counted_text(data: &[u8], at: usize) -> Option<(String, usize)> {
    let count = usize::from(short(data, at)?);
    let end = at + 2 + count * 2;
    Some((wide_text(data.get(at + 2..end)?), end))
}

fn wide_text(bytes: &[u8]) -> String {
    let units: Vec<u16> = bytes.chunks_exact(2).map(|pair| u16::from_le_bytes([pair[0], pair[1]])).collect();
    String::from_utf16_lossy(&units)
}

/// The first numbers of a table of places: one more than the things of `size` bytes after them.
fn places(table: &[u8], size: usize) -> Vec<usize> {
    if table.len() < 4 {
        return Vec::new();
    }
    let count = (table.len() - 4) / (4 + size);
    (0..=count).filter_map(|index| long(table, index * 4)).map(|place| place as usize).collect()
}

// ---- property changes ----

/// Runs `visit` on each change of `list`: its code and what it is set to.
pub fn each_change<'a>(mut list: &'a [u8], visit: &mut dyn FnMut(u16, &'a [u8])) {
    while let Some(code) = short(list, 0) {
        let rest = &list[2..];
        let Some((skip, length)) = change_length(code, rest) else { return };
        let Some(value) = rest.get(skip..skip + length) else { return };
        visit(code, value);
        list = &rest[skip + length..];
    }
}

/// How many bytes of `rest` tell a change's length, and how many it then takes.
fn change_length(code: u16, rest: &[u8]) -> Option<(usize, usize)> {
    Some(match code >> 13 {
        0 | 1 => (0, 1),
        2 | 4 | 5 => (0, 2),
        3 => (0, 4),
        7 => (0, 3),
        _ => match (code, *rest.first()?) {
            // A row's cells count in two bytes, themselves in part.
            (0xD608, _) => (2, usize::from(short(rest, 0)?).saturating_sub(1)),
            // A long list of tabs counts its parts instead.
            (0xC615, 255) => {
                let cleared = usize::from(*rest.get(1)?);
                let set = usize::from(*rest.get(2 + cleared * 4)?);
                (1, 2 + cleared * 4 + set * 3)
            }
            (_, length) => (1, usize::from(length)),
        },
    })
}

// ---- what the tables hold ----

#[derive(Clone, Default)]
pub struct Style {
    pub name: String,
    /// Word's own number for a built-in style: 0 is Normal, 1 to 9 the headings.
    pub built_in: u16,
    pub character: bool,
    /// The style it is based on; 0xFFF for none.
    pub base: u16,
    pub paragraph: Vec<u8>,
    pub letters: Vec<u8>,
}

pub struct Piece {
    /// The first letter and the one after the last.
    pub from: usize,
    pub to: usize,
    /// Where its bytes begin, and whether a letter is one byte.
    pub place: u32,
    pub narrow: bool,
    /// Changes over all of it.
    pub changes: Vec<u8>,
}

/// Property changes of a stretch of the WordDocument stream.
pub struct Stretch {
    pub from: u32,
    pub to: u32,
    pub style: u16,
    pub changes: Range<usize>,
}

/// Where a drawing object stands.
#[derive(Clone, Copy)]
pub struct Anchor {
    /// The letter it hangs on.
    pub at: usize,
    pub shape: u32,
    /// Left, top, right, bottom, in twentieths of a point.
    pub sides: [i32; 4],
    pub flags: u16,
}

/// A picture's kind and bytes.
pub type Blip = (&'static str, Vec<u8>);
/// A list in the flow, and the paragraph changes of its levels.
pub type ListLooks = (usize, Vec<Vec<u8>>);

pub struct Parts<'a> {
    pub main: &'a [u8],
    pub table: &'a [u8],
}

impl<'a> Parts<'a> {
    /// Part `index` of the table stream, as the document's head places them.
    pub fn part(&self, index: usize) -> Option<&'a [u8]> {
        let (at, length) = (long(self.main, 0x9A + index * 8)? as usize, long(self.main, 0x9E + index * 8)? as usize);
        if length == 0 { None } else { self.table.get(at..at.checked_add(length)?) }
    }

    /// The whole text, notes and headers with it, and the pieces it lies in.
    pub fn text(&self) -> Option<(Vec<u16>, Vec<Piece>)> {
        let mut rest = self.part(33)?;
        let mut changes: Vec<&[u8]> = Vec::new();
        let table = loop {
            match rest.first()? {
                1 => {
                    let length = usize::from(short(rest, 1)?);
                    changes.push(rest.get(3..3 + length)?);
                    rest = &rest[3 + length..];
                }
                2 => {
                    let length = long(rest, 1)? as usize;
                    break rest.get(5..length.checked_add(5)?)?;
                }
                _ => return None,
            }
        };
        // Letters of one byte are Windows' own Latin ones.
        let narrow_letters: Vec<u16> = (0..=255u8).map(|byte| {
            codepage::decode_loose(1252, &[byte]).chars().next().and_then(|letter| u16::try_from(u32::from(letter)).ok()).unwrap_or(u16::from(byte))
        }).collect();
        let bounds = places(table, 8);
        let mut text: Vec<u16> = Vec::new();
        let mut pieces = Vec::new();
        for (index, pair) in bounds.windows(2).enumerate() {
            let (from, to) = (pair[0], pair[1]);
            if from != text.len() || to < from || to > MOST {
                return None;
            }
            let at = bounds.len() * 4 + index * 8;
            let (told, modifier) = (long(table, at + 2)?, short(table, at + 6)?);
            let narrow = told & 0x4000_0000 != 0;
            let place = if narrow { (told & 0x3FFF_FFFF) / 2 } else { told & 0x3FFF_FFFF };
            let length = if narrow { to - from } else { (to - from) * 2 };
            let bytes = self.main.get(place as usize..(place as usize).checked_add(length)?)?;
            if narrow {
                text.extend(bytes.iter().map(|byte| narrow_letters[usize::from(*byte)]));
            } else {
                text.extend(bytes.chunks_exact(2).map(|pair| u16::from_le_bytes([pair[0], pair[1]])));
            }
            let change = if modifier & 1 != 0 { changes.get(usize::from(modifier >> 1)).map(|list| list.to_vec()) } else { None };
            pieces.push(Piece { from, to, place, narrow, changes: change.unwrap_or_default() });
        }
        (!text.is_empty()).then_some((text, pieces))
    }

    /// The property changes of letters or of paragraphs, kept in pages of 512 bytes.
    pub fn stretches(&self, part: usize, paragraph: bool) -> Vec<Stretch> {
        let Some(list) = self.part(part) else { return Vec::new() };
        let count = list.len().saturating_sub(4) / 8;
        let mut found = Vec::new();
        for index in 0..count {
            let Some(number) = long(list, (count + 1 + index) * 4) else { break };
            let start = (number & 0x3F_FFFF) as usize * 512;
            let Some(page) = self.main.get(start..start + 512) else { continue };
            let runs = usize::from(page[511]);
            for run in 0..runs {
                let (Some(from), Some(to)) = (long(page, run * 4), long(page, run * 4 + 4)) else { break };
                let size = if paragraph { 13 } else { 1 };
                let Some(place) = page.get((runs + 1) * 4 + run * size).map(|place| usize::from(*place) * 2) else { break };
                let mut stretch = Stretch { from, to, style: 0, changes: 0..0 };
                if place != 0 {
                    let told = usize::from(page[place]);
                    let (mut at, mut length) = if !paragraph {
                        (place + 1, told)
                    } else if told == 0 {
                        (place + 2, usize::from(page.get(place + 1).copied().unwrap_or(0)) * 2)
                    } else {
                        (place + 1, told * 2 - 1)
                    };
                    if paragraph {
                        stretch.style = short(page, at).unwrap_or(0);
                        at += 2;
                        length = length.saturating_sub(2);
                    }
                    let end = (at + length).min(511);
                    stretch.changes = start + at.min(end)..start + end;
                }
                found.push(stretch);
            }
        }
        found.sort_by_key(|stretch| stretch.from);
        found
    }

    pub fn fonts(&self) -> Vec<String> {
        let Some(list) = self.part(15) else { return Vec::new() };
        let mut at = if short(list, 0) == Some(0xFFFF) { 2 } else { 0 };
        let count = usize::from(short(list, at).unwrap_or(0));
        at += 4;
        let mut names = Vec::new();
        for _ in 0..count {
            let Some(length) = list.get(at).map(|length| usize::from(*length)) else { break };
            let name = list.get(at + 40..at + 1 + length).map(wide_text).unwrap_or_default();
            names.push(name.split('\0').next().unwrap_or_default().to_owned());
            at += length + 1;
        }
        names
    }

    /// The styles, and the usual fonts for Latin and for East Asian letters.
    pub fn styles(&self) -> (Vec<Style>, [u16; 2]) {
        let Some(sheet) = self.part(1) else { return (Vec::new(), [0, 0]) };
        let head = usize::from(short(sheet, 0).unwrap_or(0));
        let count = usize::from(short(sheet, 2).unwrap_or(0));
        let fixed = usize::from(short(sheet, 4).unwrap_or(10));
        let usual = [short(sheet, 14).unwrap_or(0), short(sheet, 16).unwrap_or(0)];
        let mut at = 2 + head;
        let mut styles = Vec::new();
        for _ in 0..count.min(4096) {
            let Some(length) = short(sheet, at).map(usize::from) else { break };
            let one = sheet.get(at + 2..at + 2 + length).unwrap_or_default();
            at += 2 + length + length % 2;
            styles.push(style(one, fixed).unwrap_or_default());
        }
        (styles, usual)
    }

    /// The texts that marks in the body lead to: part `marks` tells where the marks are, with
    /// `size` bytes on each, and part `texts` where each text is from `at` on.
    pub fn stories(&self, marks: usize, size: usize, texts: usize, at: usize) -> Vec<(usize, Range<usize>)> {
        let (Some(marks), Some(texts)) = (self.part(marks), self.part(texts)) else { return Vec::new() };
        let marks = places(marks, size);
        let texts = places(texts, 0);
        // The last mark's place is only where the text ends.
        marks.iter().take(marks.len().saturating_sub(1)).zip(texts.windows(2))
            .map(|(mark, pair)| (*mark, at + pair[0]..at + pair[1].max(pair[0]))).collect()
    }

    /// The comments by where their marks are: who wrote each, and its text.
    pub fn comments(&self, at: usize) -> HashMap<usize, (String, Range<usize>)> {
        let mut names = Vec::new();
        if let Some(list) = self.part(36) {
            let mut at = 0;
            while let Some((name, next)) = counted_text(list, at) {
                names.push(name);
                at = next;
            }
        }
        let Some(list) = self.part(4) else { return HashMap::new() };
        let first = places(list, 30).len() * 4;
        self.stories(4, 30, 5, at).into_iter().enumerate().map(|(index, (mark, range))| {
            let author = short(list, first + index * 30 + 20).and_then(|author| names.get(usize::from(author))).cloned().unwrap_or_default();
            (mark, (author, range))
        }).collect()
    }

    /// Where each section lies in the body, with the property changes of its page.
    pub fn sections(&self, body: usize) -> Vec<(Range<usize>, Vec<u8>)> {
        let list = self.part(6).unwrap_or_default();
        let bounds = places(list, 12);
        let mut found = Vec::new();
        for (index, pair) in bounds.windows(2).enumerate() {
            let place = long(list, bounds.len() * 4 + index * 12 + 2).filter(|place| *place != u32::MAX).map(|place| place as usize);
            let changes = place.and_then(|place| {
                let length = usize::from(short(self.main, place)?);
                self.main.get(place + 2..place + 2 + length)
            }).unwrap_or_default();
            let range = pair[0].min(body)..pair[1].min(body);
            if !range.is_empty() {
                found.push((range, changes.to_vec()));
            }
        }
        if found.is_empty() {
            found.push((0..body, Vec::new()));
        }
        found
    }

    pub fn anchors(&self) -> Vec<Anchor> {
        let list = self.part(40).unwrap_or_default();
        let marks = places(list, 26);
        marks.iter().take(marks.len().saturating_sub(1)).enumerate().filter_map(|(index, at)| {
            let one = list.get(marks.len() * 4 + index * 26..)?;
            let side = |index: usize| long(one, 4 + index * 4).map(|side| side as i32);
            Some(Anchor { at: *at, shape: long(one, 0)?, sides: [side(0)?, side(1)?, side(2)?, side(3)?], flags: short(one, 20)? })
        }).collect()
    }

    /// The pictures of drawing objects, and which object shows which.
    pub fn drawings(&self) -> (Vec<Option<Blip>>, HashMap<u32, usize>) {
        let mut store = Vec::new();
        let mut shapes = HashMap::new();
        let Some(mut rest) = self.part(50) else { return (store, shapes) };
        if let Some((0xF000, _, inside, after)) = record(rest) {
            for (kind, _, list) in records(inside) {
                if kind == 0xF001 {
                    store = records(list).into_iter().map(|(kind, instance, body)| blip(kind, instance, body, self.main)).collect();
                }
            }
            rest = after;
        }
        // The drawings of the body and of the headers, each after a byte that tells which.
        while let Some((_, _, inside, after)) = rest.get(1..).and_then(record) {
            find_shapes(inside, &mut shapes, 0);
            rest = after;
        }
        (store, shapes)
    }

    /// The list instances paragraphs name, each with its list, which goes into `flow`.
    pub fn lists(&self, flow: &mut Flow) -> Vec<Option<ListLooks>> {
        let (Some(list), Some(instances)) = (self.part(73), self.part(74)) else { return Vec::new() };
        let Some(place) = long(self.main, 0x9A + 73 * 8) else { return Vec::new() };
        // The levels follow the lists, all of one list after all of the one before.
        let mut levels_at = place as usize + list.len();
        let mut known: HashMap<u32, ListLooks> = HashMap::new();
        for index in 0..usize::from(short(list, 0).unwrap_or(0)) {
            let Some(head) = list.get(2 + index * 28..2 + index * 28 + 28) else { break };
            let count = if head[26] & 1 != 0 { 1 } else { 9 };
            let (mut levels, mut looks) = (Vec::new(), Vec::new());
            for _ in 0..count {
                let Some((level, look, next)) = list_level(self.table, levels_at) else { return Vec::new() };
                levels.push(level);
                looks.push(look);
                levels_at = next;
            }
            known.insert(long(head, 0).unwrap_or(0), (flow.add_list(ListDefinition { levels }), looks));
        }
        let count = long(instances, 0).unwrap_or(0).min(65_535) as usize;
        (0..count).map(|index| known.get(&long(instances, 4 + index * 16)?).cloned()).collect()
    }
}

fn style(one: &[u8], fixed: usize) -> Option<Style> {
    let kind = short(one, 2)?;
    let count = short(one, 4)? & 15;
    let (name, after) = counted_text(one, fixed)?;
    let mut style = Style { name, built_in: short(one, 0)? & 0xFFF, character: kind & 15 == 2, base: kind >> 4, ..Style::default() };
    // After the name's closing zero.
    let mut at = after + 2;
    for index in 0..count {
        at += at % 2;
        let Some(length) = short(one, at).map(usize::from) else { break };
        let changes = one.get(at + 2..at + 2 + length).unwrap_or_default();
        match (kind & 15, index) {
            // A paragraph style says its own number first.
            (1, 0) => style.paragraph = changes.get(2..).unwrap_or_default().to_vec(),
            (1, 1) | (2, 0) => style.letters = changes.to_vec(),
            _ => {}
        }
        at += 2 + length;
    }
    Some(style)
}

/// One level of a list: how it counts, its paragraph changes, and where the next one begins.
fn list_level(table: &[u8], at: usize) -> Option<(ListLevel, Vec<u8>, usize)> {
    let head = table.get(at..at.checked_add(28)?)?;
    let (letters, paragraph) = (usize::from(head[24]), usize::from(head[25]));
    let look = table.get(at + 28..at + 28 + paragraph)?.to_vec();
    let (text, next) = counted_text(table, at + 28 + paragraph + letters)?;
    let kind = i32::from(head[4]);
    let level = if kind == 23 {
        ListLevel::bullet(readable_bullet(text.chars().next().unwrap_or('●')))
    } else {
        // Letters below nine stand for the numbers of the levels.
        let pattern: String = text.chars().map(|letter| if (letter as u32) < 9 { format!("^{}", letter as u32 + 1) } else { letter.to_string() }).collect();
        ListLevel::number(format_of_kind(kind), &pattern, long(head, 0)?.min(1_000_000))
    };
    Some((level, look, next))
}

// ---- drawings ----

/// The first record of `data`: its kind, its number, what it holds, and what follows it.
fn record(data: &[u8]) -> Option<(u16, u16, &[u8], &[u8])> {
    let (head, kind, length) = (short(data, 0)?, short(data, 2)?, long(data, 4)? as usize);
    let end = length.checked_add(8)?.min(data.len());
    Some((kind, head >> 4, &data[8..end], &data[end..]))
}

pub fn records(mut data: &[u8]) -> Vec<(u16, u16, &[u8])> {
    let mut found = Vec::new();
    while let Some((kind, instance, body, after)) = record(data) {
        found.push((kind, instance, body));
        data = after;
    }
    found
}

/// The picture a record holds, or leads to in the WordDocument stream.
pub fn blip(kind: u16, instance: u16, body: &[u8], main: &[u8]) -> Option<Blip> {
    if kind == 0xF007 {
        let name = usize::from(*body.get(33)?);
        let held = body.get(36 + name..).and_then(record).or_else(|| {
            let place = long(body, 28).filter(|place| *place != u32::MAX)? as usize;
            record(main.get(place..)?)
        });
        let (kind, instance, body, _) = held?;
        return if kind == 0xF007 { None } else { blip(kind, instance, body, main) };
    }
    // An odd number means two names of sixteen bytes before the picture.
    let names = if instance & 1 != 0 { 32 } else { 16 };
    let name = match kind {
        0xF01A => "emf",
        0xF01B => "wmf",
        0xF01D | 0xF02A => "jpg",
        0xF01E => "png",
        0xF01F => "dib",
        0xF029 => "tif",
        _ => return None,
    };
    if !matches!(name, "emf" | "wmf") {
        return body.get(names + 1..).map(|data| (name, data.to_vec()));
    }
    let head = body.get(names..names + 34)?;
    let data = body.get(names + 34..)?;
    if head[32] != 0 {
        return Some((name, data.to_vec()));
    }
    miniz_oxide::inflate::decompress_to_vec_zlib_with_limit(data, MOST).ok().map(|data| (name, data))
}

/// Which picture of the store each drawing object in `data` shows.
fn find_shapes(data: &[u8], shapes: &mut HashMap<u32, usize>, depth: usize) {
    if depth > 16 {
        return;
    }
    let held = records(data);
    let number = held.iter().find(|(kind, ..)| *kind == 0xF00A).and_then(|(_, _, body)| long(body, 0));
    for (kind, instance, body) in held {
        match kind {
            0xF002..=0xF004 => find_shapes(body, shapes, depth + 1),
            0xF00B => {
                // Property 260 is the picture, counted from 1.
                let picture = (0..usize::from(instance)).find(|index| short(body, index * 6).is_some_and(|property| property & 0x3FFF == 260))
                    .and_then(|index| long(body, index * 6 + 2));
                if let (Some(number), Some(picture)) = (number, picture.filter(|picture| *picture > 0)) {
                    shapes.insert(number, picture as usize - 1);
                }
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn changes_are_as_long_as_their_codes_say() {
        // Bold, a size, a colour, a row's cells whose count takes in one byte of itself, and italic.
        let list = [0x35, 0x08, 1, 0x43, 0x4A, 24, 0, 0x70, 0x68, 1, 2, 3, 0, 0x08, 0xD6, 4, 0, 7, 8, 9, 0x36, 0x08, 1];
        let mut found = Vec::new();
        each_change(&list, &mut |code, value| found.push((code, value.to_vec())));
        assert_eq!(found, [(0x0835, vec![1]), (0x4A43, vec![24, 0]), (0x6870, vec![1, 2, 3, 0]), (0xD608, vec![7, 8, 9]), (0x0836, vec![1])]);
    }

    #[test]
    fn a_drawing_object_leads_to_its_picture() {
        let record = |instance: u16, kind: u16, body: &[u8]| {
            [&(instance << 4).to_le_bytes()[..], &kind.to_le_bytes(), &(body.len() as u32).to_le_bytes(), body].concat()
        };
        let shape = [record(75, 0xF00A, &[2, 4, 0, 0, 0, 0, 0, 0]), record(1, 0xF00B, &[4, 1, 1, 0, 0, 0])].concat();
        let mut shapes = HashMap::new();
        find_shapes(&record(0, 0xF003, &record(0, 0xF004, &shape)), &mut shapes, 0);
        assert_eq!(shapes, HashMap::from([(1026, 0)]));
        let picture = [&[0u8; 17][..], b"\x89PNG"].concat();
        let entry = [&[0u8; 36][..], &record(0x6E0, 0xF01E, &picture)].concat();
        assert_eq!(blip(0xF007, 6, &entry, &[]), Some(("png", b"\x89PNG".to_vec())));
    }
}
