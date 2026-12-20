//! What a PDF's pages draw: letters with their fonts, ruling lines, filled boxes and pictures.
//! Positions are in points from the page's top left corner.
use std::collections::HashMap;
use std::rc::Rc;

use super::codepage;
use super::pdf_unlock::{Cipher, Key, Lock};

const MAX_STREAM: usize = 256 * 1024 * 1024;

#[derive(Debug, Clone)]
pub enum Object {
    Null,
    Bool(bool),
    Number(f64),
    Text(Vec<u8>),
    Name(String),
    Array(Vec<Object>),
    Dictionary(Dictionary),
    Stream(Rc<Dictionary>, usize, usize),
    Reference(u32),
    /// An operator of a page's content.
    Word(String),
}

pub type Dictionary = HashMap<String, Object>;

#[derive(Debug, Clone)]
pub struct Glyph {
    pub text: String,
    pub x: f64,
    /// The baseline.
    pub y: f64,
    pub width: f64,
    pub size: f64,
    pub font: usize,
    pub color: u32,
}

#[derive(Debug, Clone, Default)]
pub struct FontLook {
    pub name: String,
    pub bold: bool,
    pub italic: bool,
}

#[derive(Debug, Clone, Copy)]
pub struct Shape {
    pub left: f64,
    pub top: f64,
    pub right: f64,
    pub bottom: f64,
    pub color: u32,
    /// The thickness of a stroked line; none for a filled box.
    pub stroke: Option<f64>,
}

#[derive(Debug, Clone)]
pub struct Placed {
    pub left: f64,
    pub top: f64,
    pub right: f64,
    pub bottom: f64,
    /// A JPEG file as it is in the PDF; none when the page must be drawn to get the picture.
    pub jpeg: Option<Vec<u8>>,
}

#[derive(Debug, Clone, Default)]
pub struct Page {
    pub width: f64,
    pub height: f64,
    pub glyphs: Vec<Glyph>,
    pub shapes: Vec<Shape>,
    pub pictures: Vec<Placed>,
    /// The boxes of curves and slanted lines, which no table or text line is made of.
    pub curves: Vec<Shape>,
}

pub struct Pdf {
    pub pages: Vec<Page>,
    pub fonts: Vec<FontLook>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PdfError {
    NotPdf,
    /// It opens only with a password, and the one given is not it.
    Password,
    /// It opens, but only its owner may take out what is in it.
    NoCopying,
    /// It is locked in a way other than with a password.
    Protected,
    Damaged,
}

struct File<'a> {
    data: &'a [u8],
    objects: HashMap<u32, Object>,
    /// Where each stream's bytes begin → its object's number and generation, which its lock needs.
    owners: HashMap<usize, (u32, u32)>,
    key: Option<Key>,
}

struct Lexer<'a> {
    data: &'a [u8],
    at: usize,
}

fn blank(byte: u8) -> bool {
    matches!(byte, 0 | 9 | 10 | 12 | 13 | 32)
}

fn delimiter(byte: u8) -> bool {
    matches!(byte, b'(' | b')' | b'<' | b'>' | b'[' | b']' | b'{' | b'}' | b'/' | b'%')
}

impl<'a> Lexer<'a> {
    fn skip(&mut self) {
        while let Some(byte) = self.data.get(self.at) {
            if blank(*byte) {
                self.at += 1;
            } else if *byte == b'%' {
                while self.data.get(self.at).is_some_and(|byte| !matches!(byte, b'\n' | b'\r')) {
                    self.at += 1;
                }
            } else {
                return;
            }
        }
    }

    fn word(&mut self) -> &'a [u8] {
        let start = self.at;
        while self.data.get(self.at).is_some_and(|byte| !blank(*byte) && !delimiter(*byte)) {
            self.at += 1;
        }
        &self.data[start..self.at]
    }

    /// The next object or operator. `references` is off in page contents, which have none.
    fn next(&mut self, references: bool, depth: usize) -> Option<Object> {
        self.skip();
        let first = *self.data.get(self.at)?;
        match first {
            b'/' => {
                self.at += 1;
                let raw = self.word();
                let mut name = Vec::with_capacity(raw.len());
                let mut index = 0;
                while index < raw.len() {
                    let coded = (raw[index] == b'#').then(|| raw.get(index + 1..index + 3)).flatten()
                        .and_then(|digits| u8::from_str_radix(std::str::from_utf8(digits).ok()?, 16).ok());
                    name.push(coded.unwrap_or(raw[index]));
                    index += if coded.is_some() { 3 } else { 1 };
                }
                Some(Object::Name(String::from_utf8(name).unwrap_or_else(|error| codepage::decode_loose(949, error.as_bytes()))))
            }
            b'(' => Some(Object::Text(self.literal())),
            b'<' if self.data.get(self.at + 1) == Some(&b'<') => {
                self.at += 2;
                let mut found = Dictionary::new();
                loop {
                    self.skip();
                    if self.data.get(self.at..self.at + 2) == Some(&b">>"[..]) {
                        self.at += 2;
                        break;
                    }
                    if depth > 100 {
                        return None;
                    }
                    match self.next(references, depth + 1)? {
                        Object::Name(name) => {
                            let value = self.next(references, depth + 1)?;
                            found.insert(name, value);
                        }
                        Object::Word(word) if word == "endobj" => return None,
                        _ => {}
                    }
                }
                Some(Object::Dictionary(found))
            }
            b'<' => {
                self.at += 1;
                let mut digits = Vec::new();
                while let Some(byte) = self.data.get(self.at).copied() {
                    self.at += 1;
                    if byte == b'>' {
                        break;
                    }
                    digits.extend((byte as char).to_digit(16).map(|digit| digit as u8));
                }
                Some(Object::Text(digits.chunks(2).map(|pair| pair[0] << 4 | pair.get(1).copied().unwrap_or(0)).collect()))
            }
            b'[' => {
                self.at += 1;
                let mut items = Vec::new();
                loop {
                    self.skip();
                    match self.data.get(self.at)? {
                        b']' => {
                            self.at += 1;
                            return Some(Object::Array(items));
                        }
                        _ if depth > 100 => return None,
                        _ => items.push(self.next(references, depth + 1)?),
                    }
                }
            }
            b')' | b'>' | b']' | b'{' | b'}' => {
                self.at += 1;
                Some(Object::Word((first as char).to_string()))
            }
            _ => {
                let word = std::str::from_utf8(self.word()).unwrap_or("?");
                if let Some(number) = number(word) {
                    if references && number >= 0.0 && number.fract() == 0.0 {
                        // "12 0 R"
                        let back = self.at;
                        self.skip();
                        let second = self.word();
                        self.skip();
                        if !second.is_empty() && second.iter().all(u8::is_ascii_digit) && self.word() == b"R" {
                            return Some(Object::Reference(number as u32));
                        }
                        self.at = back;
                    }
                    return Some(Object::Number(number));
                }
                Some(match word {
                    "true" => Object::Bool(true),
                    "false" => Object::Bool(false),
                    "null" => Object::Null,
                    word => Object::Word(word.to_owned()),
                })
            }
        }
    }

    fn literal(&mut self) -> Vec<u8> {
        self.at += 1;
        let mut out = Vec::new();
        let mut depth = 1;
        while let Some(byte) = self.data.get(self.at).copied() {
            self.at += 1;
            match byte {
                b'(' => depth += 1,
                b')' => {
                    depth -= 1;
                    if depth == 0 {
                        break;
                    }
                }
                b'\\' => {
                    let Some(next) = self.data.get(self.at).copied() else { break };
                    self.at += 1;
                    match next {
                        b'n' => out.push(b'\n'),
                        b'r' => out.push(b'\r'),
                        b't' => out.push(b'\t'),
                        b'b' => out.push(8),
                        b'f' => out.push(12),
                        b'\n' => {}
                        b'\r' => {
                            if self.data.get(self.at) == Some(&b'\n') {
                                self.at += 1;
                            }
                        }
                        b'0'..=b'7' => {
                            let mut value = u32::from(next - b'0');
                            for _ in 0..2 {
                                match self.data.get(self.at) {
                                    Some(digit @ b'0'..=b'7') => {
                                        value = value * 8 + u32::from(digit - b'0');
                                        self.at += 1;
                                    }
                                    _ => break,
                                }
                            }
                            out.push(value as u8);
                        }
                        other => out.push(other),
                    }
                    continue;
                }
                _ => {}
            }
            out.push(byte);
        }
        out
    }
}

fn number(word: &str) -> Option<f64> {
    let first = *word.as_bytes().first()?;
    (first.is_ascii_digit() || matches!(first, b'+' | b'-' | b'.')).then(|| word.parse::<f64>().ok().or_else(|| {
        // "--5" and "5-3" are found in old files.
        word.trim_start_matches('-').split('-').next()?.parse::<f64>().ok()
    })).flatten().filter(|number| number.is_finite())
}

fn find(data: &[u8], from: usize, wanted: &[u8]) -> Option<usize> {
    data.get(from..)?.windows(wanted.len()).position(|part| part == wanted).map(|at| from + at)
}

impl Object {
    fn number(&self) -> Option<f64> {
        match self {
            Self::Number(number) => Some(*number),
            _ => None,
        }
    }

    fn name(&self) -> Option<&str> {
        match self {
            Self::Name(name) => Some(name),
            _ => None,
        }
    }

    fn dictionary(&self) -> Option<&Dictionary> {
        match self {
            Self::Dictionary(dictionary) => Some(dictionary),
            Self::Stream(dictionary, ..) => Some(dictionary),
            _ => None,
        }
    }
}

impl<'a> File<'a> {
    /// Reads every object by going through the file, so a broken table of places does not matter.
    fn open(data: &'a [u8], password: &str) -> Result<Self, PdfError> {
        if find(&data[..data.len().min(1024)], 0, b"%PDF-").is_none() {
            return Err(PdfError::NotPdf);
        }
        let mut file = Self { data, objects: HashMap::new(), owners: HashMap::new(), key: None };
        // The last trailer that tells how the file is locked, if it is.
        let mut locked: Option<Dictionary> = None;
        let mut at = 0;
        let mut packed = Vec::new();
        while let Some(found) = find(data, at, b"obj") {
            at = found + 3;
            // "12 0 obj", not "endobj".
            let mut back = found;
            let mut take = |digits: bool| {
                let end = back;
                while back > 0 && (if digits { data[back - 1].is_ascii_digit() } else { blank(data[back - 1]) }) {
                    back -= 1;
                }
                back..end
            };
            take(false);
            let generation = take(true);
            let gap = take(false);
            let id = take(true);
            if generation.is_empty() || gap.is_empty() || id.is_empty() {
                continue;
            }
            let count = |range: std::ops::Range<usize>| std::str::from_utf8(&data[range]).ok().and_then(|digits| digits.parse::<u32>().ok());
            let Some(id) = count(id) else { continue };
            let generation = count(generation).unwrap_or(0);
            let mut lexer = Lexer { data, at };
            let Some(object) = lexer.next(true, 0) else { continue };
            at = lexer.at;
            lexer.skip();
            let object = match object {
                Object::Dictionary(dictionary) if data.get(lexer.at..lexer.at + 6) == Some(&b"stream"[..]) => {
                    let mut start = lexer.at + 6;
                    if data.get(start) == Some(&b'\r') {
                        start += 1;
                    }
                    if data.get(start) == Some(&b'\n') {
                        start += 1;
                    }
                    let given = dictionary.get("Length").and_then(Object::number).map(|length| start + length.max(0.0) as usize);
                    // The length counts only when the stream's end is where it says.
                    let end = given.filter(|end| data.get(*end..(*end + 12).min(data.len())).is_some_and(|tail| find(tail, 0, b"endst").is_some()))
                        .or_else(|| find(data, start, b"endstream")).unwrap_or(data.len());
                    at = end;
                    if dictionary.get("Type").and_then(Object::name) == Some("ObjStm") {
                        packed.push(id);
                    }
                    if dictionary.contains_key("Encrypt") {
                        locked = Some(dictionary.clone());
                    }
                    file.owners.insert(start, (id, generation));
                    Object::Stream(Rc::new(dictionary), start, end)
                }
                object => object,
            };
            file.objects.insert(id, object);
        }
        if let Some(trailer) = data.windows(7).rposition(|part| part == b"trailer") {
            let mut lexer = Lexer { data, at: trailer + 7 };
            if let Some(Object::Dictionary(trailer)) = lexer.next(true, 0)
                && trailer.contains_key("Encrypt")
            {
                locked = Some(trailer);
            }
        }
        if let Some(trailer) = locked {
            file.key = Some(file.lock(&trailer)?.open(password)?);
        }
        for id in packed {
            let Some(stream) = file.objects.get(&id).cloned() else { continue };
            let Some(dictionary) = stream.dictionary() else { continue };
            let (Some(count), Some(first)) = (file.number(dictionary, "N"), file.number(dictionary, "First")) else { continue };
            let Some(bytes) = file.stream(&stream) else { continue };
            let mut head = Lexer { data: &bytes, at: 0 };
            let mut places = Vec::new();
            for _ in 0..(count.max(0.0) as usize).min(100_000) {
                let (Some(Object::Number(id)), Some(Object::Number(at))) = (head.next(false, 0), head.next(false, 0)) else { break };
                places.push((id as u32, first as usize + at.max(0.0) as usize));
            }
            for (id, at) in places {
                if let Some(object) = (Lexer { data: &bytes, at }).next(true, 0) {
                    // An object written again later in the file as itself stands.
                    file.objects.entry(id).or_insert(object);
                }
            }
        }
        Ok(file)
    }

    /// How the file is locked, from its trailer.
    fn lock(&self, trailer: &Dictionary) -> Result<Lock, PdfError> {
        let settings = self.inside(trailer, "Encrypt");
        if self.get(&settings, "Filter").name() != Some("Standard") {
            return Err(PdfError::Protected);
        }
        let number = |name: &str, usual: f64| self.number(&settings, name).unwrap_or(usual);
        let bytes = |name: &str| match self.get(&settings, name) {
            Object::Text(bytes) => bytes,
            _ => Vec::new(),
        };
        let version = number("V", 0.0) as i32;
        let named = |name: &str| {
            let filter = self.get(&settings, name);
            let Some(filter) = filter.name().filter(|name| *name != "Identity") else { return Some(Cipher::Plain) };
            let how = self.inside(&self.inside(&settings, "CF"), filter);
            match self.get(&how, "CFM").name() {
                Some("V2") => Some(Cipher::Rc4),
                Some("AESV2") => Some(Cipher::Aes128),
                Some("AESV3") => Some(Cipher::Aes256),
                Some("None") | None => Some(Cipher::Plain),
                Some(_) => None,
            }
        };
        let (cipher, length) = match version {
            1 => (Cipher::Rc4, 5),
            2 | 3 => (Cipher::Rc4, number("Length", 40.0) as usize / 8),
            4 => (named("StmF").ok_or(PdfError::Protected)?, 16),
            5 => (named("StmF").ok_or(PdfError::Protected)?, 32),
            _ => return Err(PdfError::Protected),
        };
        let id = match self.get(trailer, "ID") {
            Object::Array(parts) => match parts.first().map(|part| self.resolve(part)) {
                Some(Object::Text(id)) => id,
                _ => Vec::new(),
            },
            _ => Vec::new(),
        };
        Ok(Lock {
            cipher, revision: number("R", 0.0) as i32, length, permissions: number("P", 0.0) as i64 as i32, owner: bytes("O"), user: bytes("U"),
            owner_key: bytes("OE"), user_key: bytes("UE"), id, metadata: !matches!(self.get(&settings, "EncryptMetadata"), Object::Bool(false)),
        })
    }

    /// The bytes of the stream that begins at `start`, with the file's lock taken off.
    fn opened(&self, dictionary: &Dictionary, start: usize, end: usize) -> Option<Vec<u8>> {
        let bytes = self.data.get(start..end)?;
        let free = self.get(dictionary, "Type").name() == Some("XRef") || self.filters(dictionary).first().is_some_and(|(filter, _)| filter == "Crypt");
        match (&self.key, self.owners.get(&start)) {
            (Some(key), Some(owner)) if !free => key.stream(*owner, bytes),
            _ => Some(bytes.to_vec()),
        }
    }

    fn resolve(&self, object: &Object) -> Object {
        let mut object = object;
        for _ in 0..32 {
            match object {
                Object::Reference(id) => match self.objects.get(id) {
                    Some(next) => object = next,
                    None => return Object::Null,
                },
                object => return object.clone(),
            }
        }
        Object::Null
    }

    fn get(&self, dictionary: &Dictionary, name: &str) -> Object {
        dictionary.get(name).map_or(Object::Null, |object| self.resolve(object))
    }

    fn number(&self, dictionary: &Dictionary, name: &str) -> Option<f64> {
        self.get(dictionary, name).number()
    }

    fn inside(&self, dictionary: &Dictionary, name: &str) -> Dictionary {
        self.get(dictionary, name).dictionary().cloned().unwrap_or_default()
    }

    fn numbers(&self, object: &Object) -> Vec<f64> {
        match self.resolve(object) {
            Object::Array(items) => items.iter().filter_map(|item| self.resolve(item).number()).collect(),
            _ => Vec::new(),
        }
    }

    fn filters(&self, dictionary: &Dictionary) -> Vec<(String, Dictionary)> {
        let list = |object: Object| match object {
            Object::Array(items) => items.iter().map(|item| self.resolve(item)).collect(),
            Object::Null => Vec::new(),
            object => vec![object],
        };
        let both = |name: &str, short: &str| if dictionary.contains_key(name) { self.get(dictionary, name) } else { self.get(dictionary, short) };
        let settings = list(both("DecodeParms", "DP"));
        list(both("Filter", "F")).into_iter().enumerate().filter_map(|(index, filter)| {
            Some((filter.name()?.to_owned(), settings.get(index).and_then(Object::dictionary).cloned().unwrap_or_default()))
        }).collect()
    }

    /// A stream's bytes, unpacked; none when its packing is a picture's.
    fn stream(&self, object: &Object) -> Option<Rc<Vec<u8>>> {
        let object = self.resolve(object);
        let Object::Stream(dictionary, start, end) = &object else { return None };
        let mut bytes = self.opened(dictionary, *start, *end)?;
        for (filter, settings) in self.filters(dictionary) {
            if filter == "Crypt" {
                continue;
            }
            bytes = unpack(&filter, &bytes)?;
            let predictor = self.number(&settings, "Predictor").unwrap_or(1.0) as i32;
            if predictor > 1 {
                let value = |name: &str, usual: f64| self.number(&settings, name).unwrap_or(usual).max(1.0) as usize;
                bytes = unpredict(bytes, predictor, value("Columns", 1.0), value("Colors", 1.0), value("BitsPerComponent", 8.0));
            }
        }
        Some(Rc::new(bytes))
    }
}

fn unpack(filter: &str, bytes: &[u8]) -> Option<Vec<u8>> {
    match filter {
        "FlateDecode" | "Fl" => Some(match miniz_oxide::inflate::decompress_to_vec_zlib_with_limit(bytes, MAX_STREAM) {
            Ok(bytes) => bytes,
            // A cut stream gives what could be read.
            Err(error) if !error.output.is_empty() => error.output,
            Err(_) => miniz_oxide::inflate::decompress_to_vec_with_limit(bytes.get(2..)?, MAX_STREAM).ok()?,
        }),
        "ASCIIHexDecode" | "AHx" => {
            let digits: Vec<u8> = bytes.iter().take_while(|byte| **byte != b'>').filter_map(|byte| (*byte as char).to_digit(16)).map(|digit| digit as u8).collect();
            Some(digits.chunks(2).map(|pair| pair[0] << 4 | pair.get(1).copied().unwrap_or(0)).collect())
        }
        "ASCII85Decode" | "A85" => {
            let mut out = Vec::new();
            let mut group = Vec::with_capacity(5);
            for byte in bytes.iter().copied().filter(|byte| !blank(*byte)) {
                match byte {
                    b'~' => break,
                    b'z' if group.is_empty() => out.extend_from_slice(&[0; 4]),
                    b'!'..=b'u' => {
                        group.push(u32::from(byte - b'!'));
                        if group.len() == 5 {
                            let value = group.iter().fold(0u32, |value, digit| value.wrapping_mul(85).wrapping_add(*digit));
                            out.extend_from_slice(&value.to_be_bytes());
                            group.clear();
                        }
                    }
                    _ => {}
                }
            }
            if group.len() > 1 {
                let count = group.len() - 1;
                group.resize(5, 84);
                let value = group.iter().fold(0u32, |value, digit| value.wrapping_mul(85).wrapping_add(*digit));
                out.extend_from_slice(&value.to_be_bytes()[..count]);
            }
            Some(out)
        }
        "LZWDecode" | "LZW" => Some(unpack_lzw(bytes)),
        "RunLengthDecode" | "RL" => {
            let mut out = Vec::new();
            let mut at = 0;
            while let Some(length) = bytes.get(at).copied() {
                at += 1;
                match length {
                    128 => break,
                    0..=127 => {
                        let end = (at + usize::from(length) + 1).min(bytes.len());
                        out.extend_from_slice(&bytes[at..end]);
                        at = end;
                    }
                    _ => {
                        out.extend(std::iter::repeat_n(bytes.get(at).copied().unwrap_or(0), 257 - usize::from(length)));
                        at += 1;
                    }
                }
            }
            Some(out)
        }
        _ => None,
    }
}

fn unpack_lzw(bytes: &[u8]) -> Vec<u8> {
    let mut out: Vec<u8> = Vec::new();
    // Each entry is a piece of what is already written.
    let mut table: Vec<(usize, usize)> = Vec::new();
    let (mut bits, mut held, mut width) = (0u32, 0u32, 9);
    let mut last: Option<(usize, usize)> = None;
    for byte in bytes {
        bits = bits << 8 | u32::from(*byte);
        held += 8;
        if held < width {
            continue;
        }
        held -= width;
        let code = (bits >> held & ((1 << width) - 1)) as usize;
        match code {
            256 => {
                table.clear();
                width = 9;
                last = None;
                continue;
            }
            257 => break,
            _ => {}
        }
        let start = out.len();
        match code {
            0..=255 => out.push(code as u8),
            code => match (table.get(code - 258).copied(), last) {
                (Some((from, length)), _) => out.extend_from_within(from..from + length),
                (None, Some((from, length))) => {
                    out.extend_from_within(from..from + length);
                    out.push(out[start]);
                }
                _ => break,
            },
        }
        if let Some((from, length)) = last {
            table.push((from, length + 1));
        }
        last = Some((start, out.len() - start));
        width = match table.len() + 259 { 0..=511 => 9, 512..=1023 => 10, 1024..=2047 => 11, _ => 12 };
        if out.len() > MAX_STREAM {
            break;
        }
    }
    out
}

fn unpredict(bytes: Vec<u8>, predictor: i32, columns: usize, colors: usize, depth: usize) -> Vec<u8> {
    let step = (colors * depth).div_ceil(8).max(1);
    let Some(row) = columns.checked_mul(colors * depth).map(|bits| bits.div_ceil(8)).filter(|row| (1..=MAX_STREAM).contains(row)) else { return bytes };
    if predictor == 2 {
        let mut bytes = bytes;
        if depth == 8 {
            for line in bytes.chunks_mut(row) {
                for index in step..line.len() {
                    line[index] = line[index].wrapping_add(line[index - step]);
                }
            }
        }
        return bytes;
    }
    let mut out: Vec<u8> = Vec::with_capacity(bytes.len());
    let mut above = vec![0u8; row];
    for line in bytes.chunks(row + 1) {
        let mut current = line[1..].to_vec();
        current.resize(row, 0);
        for index in 0..row {
            let left = if index >= step { current[index - step] } else { 0 };
            let up = above[index];
            let corner = if index >= step { above[index - step] } else { 0 };
            let guess = match line[0] {
                1 => left,
                2 => up,
                3 => ((u16::from(left) + u16::from(up)) / 2) as u8,
                4 => {
                    let estimate = i32::from(left) + i32::from(up) - i32::from(corner);
                    let gap = |value: u8| (estimate - i32::from(value)).abs();
                    if gap(left) <= gap(up) && gap(left) <= gap(corner) { left } else if gap(up) <= gap(corner) { up } else { corner }
                }
                _ => 0,
            };
            current[index] = current[index].wrapping_add(guess);
        }
        out.extend_from_slice(&current);
        above = current;
    }
    out
}

// ---- fonts ----

struct Font {
    look: usize,
    /// How a string is cut into codes.
    coding: Coding,
    unicode: HashMap<u32, String>,
    letters: HashMap<u32, char>,
    widths: HashMap<u32, f64>,
    usual_width: f64,
}

#[derive(Clone, Copy, PartialEq)]
enum Coding {
    Single,
    /// Two bytes a code, which a ToUnicode table explains.
    Pair,
    /// Two bytes a code that are UTF-16 themselves.
    Wide,
    /// One or two bytes in a Windows code page.
    Page(u32),
}

impl Font {
    /// The codes in `text`: how many bytes, the code, and what it shows.
    fn codes(&self, text: &[u8]) -> Vec<(usize, u32, String)> {
        let mut out = Vec::new();
        let mut at = 0;
        while at < text.len() {
            let (length, code) = match self.coding {
                Coding::Single => (1, u32::from(text[at])),
                Coding::Page(_) if text[at] < 0x81 || at + 1 >= text.len() => (1, u32::from(text[at])),
                _ if at + 1 >= text.len() => break,
                _ => (2, u32::from(text[at]) << 8 | u32::from(text[at + 1])),
            };
            let shown = self.unicode.get(&code).cloned().unwrap_or_else(|| match self.coding {
                Coding::Single => self.letters.get(&code).map(char::to_string).unwrap_or_default(),
                Coding::Pair => String::new(),
                Coding::Wide => char::from_u32(code).map(String::from).unwrap_or_default(),
                Coding::Page(page) => codepage::decode(page, &text[at..at + length]).unwrap_or_default(),
            });
            out.push((length, code, shown));
            at += length;
        }
        out
    }

    fn width(&self, code: u32) -> f64 {
        self.widths.get(&code).copied().unwrap_or(if matches!(self.coding, Coding::Page(_)) && code < 256 { self.usual_width / 2.0 } else { self.usual_width })
    }
}

/// The table a ToUnicode stream holds.
fn unicode_table(bytes: &[u8]) -> HashMap<u32, String> {
    let mut table = HashMap::new();
    let mut lexer = Lexer { data: bytes, at: 0 };
    let code = |bytes: &[u8]| bytes.iter().take(4).fold(0u32, |code, byte| code << 8 | u32::from(*byte));
    let text = |bytes: &[u8]| {
        let units: Vec<u16> = if bytes.len() == 1 { vec![u16::from(bytes[0])] } else { bytes.chunks_exact(2).map(|pair| u16::from_be_bytes([pair[0], pair[1]])).collect() };
        String::from_utf16_lossy(&units)
    };
    let mut held: Vec<Object> = Vec::new();
    while let Some(object) = lexer.next(false, 0) {
        let Object::Word(word) = &object else {
            held.push(object);
            if held.len() > 200_000 {
                break;
            }
            continue;
        };
        match word.as_str() {
            "endbfchar" => {
                for pair in held.chunks_exact(2) {
                    if let [Object::Text(from), Object::Text(to)] = pair {
                        table.insert(code(from), text(to));
                    }
                }
            }
            "endbfrange" => {
                for part in held.chunks_exact(3) {
                    let [Object::Text(first), Object::Text(last), target] = part else { continue };
                    let (first, last) = (code(first), code(last).min(code(first).saturating_add(65_535)));
                    match target {
                        Object::Text(start) => {
                            for (step, code) in (first..=last).enumerate() {
                                // Only the last unit counts on.
                                let mut bytes = start.clone();
                                if let [.., high, low] = bytes.as_mut_slice() {
                                    [*high, *low] = u16::from_be_bytes([*high, *low]).wrapping_add(step as u16).to_be_bytes();
                                }
                                table.insert(code, text(&bytes));
                            }
                        }
                        Object::Array(items) => {
                            for (code, item) in (first..=last).zip(items) {
                                if let Object::Text(to) = item {
                                    table.insert(code, text(to));
                                }
                            }
                        }
                        _ => {}
                    }
                }
            }
            _ => {}
        }
        held.clear();
    }
    table
}

/// The character a glyph's name means: "A", "uni AC00", "eacute", "a12" for none.
fn named_glyph(name: &str) -> Option<char> {
    if let Some(digits) = name.strip_prefix("uni").or_else(|| name.strip_prefix('u')).filter(|digits| digits.len() >= 4) {
        if let Some(letter) = digits.get(..digits.len().min(6)).and_then(|digits| u32::from_str_radix(if name.starts_with("uni") { &digits[..4] } else { digits }, 16).ok()).and_then(char::from_u32) {
            return Some(letter);
        }
    }
    let mut letters = name.chars();
    if let (Some(letter), None) = (letters.next(), letters.next()) {
        return Some(letter);
    }
    Some(match name {
        "space" | "nbspace" => ' ', "exclam" => '!', "quotedbl" => '"', "numbersign" => '#', "dollar" => '$', "percent" => '%', "ampersand" => '&',
        "quotesingle" => '\'', "parenleft" => '(', "parenright" => ')', "asterisk" => '*', "plus" => '+', "comma" => ',', "hyphen" | "sfthyphen" => '-',
        "period" => '.', "slash" => '/', "zero" => '0', "one" => '1', "two" => '2', "three" => '3', "four" => '4', "five" => '5', "six" => '6',
        "seven" => '7', "eight" => '8', "nine" => '9', "colon" => ':', "semicolon" => ';', "less" => '<', "equal" => '=', "greater" => '>',
        "question" => '?', "at" => '@', "bracketleft" => '[', "backslash" => '\\', "bracketright" => ']', "asciicircum" => '^', "underscore" => '_',
        "grave" => '`', "braceleft" => '{', "bar" => '|', "braceright" => '}', "asciitilde" => '~', "bullet" => '•', "endash" => '–', "emdash" => '—',
        "quoteleft" => '‘', "quoteright" => '’', "quotedblleft" => '“', "quotedblright" => '”', "ellipsis" => '…', "degree" => '°', "copyright" => '©',
        "registered" => '®', "trademark" => '™', "section" => '§', "paragraph" => '¶', "periodcentered" | "middot" => '·', "multiply" => '×', "divide" => '÷',
        "plusminus" => '±', "minus" => '−', "fi" => 'ﬁ', "fl" => 'ﬂ', "ff" => 'ﬀ', "ffi" => 'ﬃ', "ffl" => 'ﬄ', "Euro" => '€', "sterling" => '£',
        "yen" => '¥', "cent" => '¢', "eacute" => 'é', "egrave" => 'è', "ecircumflex" => 'ê', "edieresis" => 'ë', "aacute" => 'á', "agrave" => 'à',
        "acircumflex" => 'â', "adieresis" => 'ä', "ccedilla" => 'ç', "iacute" => 'í', "ntilde" => 'ñ', "oacute" => 'ó', "odieresis" => 'ö', "uacute" => 'ú',
        "udieresis" => 'ü', "Adieresis" => 'Ä', "Odieresis" => 'Ö', "Udieresis" => 'Ü', "germandbls" => 'ß', "mu" => 'µ', "onehalf" => '½',
        _ => return None,
    })
}

// ---- pages ----

type Matrix = [f64; 6];

/// `first` and then `second`.
fn joined(first: Matrix, second: Matrix) -> Matrix {
    let [a, b, c, d, e, f] = first;
    let [g, h, i, j, k, l] = second;
    [a * g + b * i, a * h + b * j, c * g + d * i, c * h + d * j, e * g + f * i + k, e * h + f * j + l]
}

fn moved(matrix: Matrix, x: f64, y: f64) -> (f64, f64) {
    (matrix[0] * x + matrix[2] * y + matrix[4], matrix[1] * x + matrix[3] * y + matrix[5])
}

#[derive(Clone)]
struct State {
    matrix: Matrix,
    fill: u32,
    stroke: u32,
    fill_space: usize,
    stroke_space: usize,
    line: f64,
    font: Option<Rc<Font>>,
    size: f64,
    letter_gap: f64,
    word_gap: f64,
    scale: f64,
    leading: f64,
    rise: f64,
    hidden: bool,
}

struct Interpreter<'f, 'a> {
    file: &'f File<'a>,
    page: Page,
    looks: &'f mut Vec<FontLook>,
    fonts: &'f mut HashMap<String, Rc<Font>>,
    drawn: usize,
}

pub fn read(data: &[u8], most: usize, password: &str) -> Result<Pdf, PdfError> {
    let file = File::open(data, password)?;
    let mut tree = Vec::new();
    let catalog = file.objects.values().filter_map(Object::dictionary)
        .find(|dictionary| dictionary.get("Type").and_then(Object::name) == Some("Catalog") && dictionary.contains_key("Pages"));
    if let Some(root) = catalog.and_then(|catalog| catalog.get("Pages")) {
        gather(&file, root, &Dictionary::new(), 0, &mut tree);
    }
    if tree.is_empty() {
        // Without its tree the pages are taken in the order of their numbers.
        let mut pages: Vec<_> = file.objects.iter().filter(|(_, object)| object.dictionary()
            .is_some_and(|dictionary| dictionary.get("Type").and_then(Object::name) == Some("Page"))).collect();
        pages.sort_by_key(|(id, _)| **id);
        tree = pages.into_iter().filter_map(|(_, object)| object.dictionary().cloned()).collect();
    }
    if tree.is_empty() {
        return Err(PdfError::Damaged);
    }
    let mut looks = Vec::new();
    let mut fonts = HashMap::new();
    let pages = tree.into_iter().take(most).map(|page| read_page(&file, &page, &mut looks, &mut fonts)).collect();
    Ok(Pdf { pages, fonts: looks })
}

/// Gathers the pages under `node`, with what they inherit.
fn gather(file: &File<'_>, node: &Object, above: &Dictionary, depth: usize, pages: &mut Vec<Dictionary>) {
    let Some(mut node) = file.resolve(node).dictionary().cloned() else { return };
    if depth > 64 || pages.len() > 20_000 {
        return;
    }
    for name in ["Resources", "MediaBox", "CropBox", "Rotate"] {
        if let (false, Some(value)) = (node.contains_key(name), above.get(name)) {
            node.insert(name.to_owned(), value.clone());
        }
    }
    match file.get(&node, "Kids") {
        Object::Array(kids) => {
            for kid in &kids {
                gather(file, kid, &node, depth + 1, pages);
            }
        }
        _ => pages.push(node),
    }
}

fn read_page(file: &File<'_>, page: &Dictionary, looks: &mut Vec<FontLook>, fonts: &mut HashMap<String, Rc<Font>>) -> Page {
    let bounds = ["CropBox", "MediaBox"].iter().find_map(|name| page.get(*name).map(|object| file.numbers(object)).filter(|sides| sides.len() == 4))
        .unwrap_or_else(|| vec![0.0, 0.0, 595.0, 842.0]);
    let (left, right) = (bounds[0].min(bounds[2]), bounds[0].max(bounds[2]));
    let (low, high) = (bounds[1].min(bounds[3]), bounds[1].max(bounds[3]));
    let (width, height) = ((right - left).clamp(10.0, 20_000.0), (high - low).clamp(10.0, 20_000.0));
    // From the page's own corner at the bottom left to one at the top left, turned as it is shown.
    let turn = (file.number(page, "Rotate").unwrap_or(0.0) as i32).rem_euclid(360);
    let (matrix, size) = match turn {
        90 => ([0.0, 1.0, 1.0, 0.0, -low, -left], (height, width)),
        180 => ([-1.0, 0.0, 0.0, 1.0, right, -low], (width, height)),
        270 => ([0.0, -1.0, -1.0, 0.0, high, right], (height, width)),
        _ => ([1.0, 0.0, 0.0, -1.0, -left, high], (width, height)),
    };
    let mut content = Vec::new();
    match page.get("Contents").map(|contents| file.resolve(contents)) {
        Some(Object::Array(parts)) => {
            for part in &parts {
                content.extend_from_slice(file.stream(part).as_deref().map_or(&[], Vec::as_slice));
                content.push(b'\n');
            }
        }
        Some(stream) => content = file.stream(&stream).as_deref().cloned().unwrap_or_default(),
        None => {}
    }
    let mut interpreter = Interpreter { file, page: Page { width: size.0, height: size.1, ..Page::default() }, looks, fonts, drawn: 0 };
    let state = State {
        matrix, fill: 0, stroke: 0, fill_space: 1, stroke_space: 1, line: 1.0, font: None, size: 0.0, letter_gap: 0.0, word_gap: 0.0, scale: 1.0,
        leading: 0.0, rise: 0.0, hidden: false,
    };
    interpreter.run(&content, &file.inside(page, "Resources"), state, 0);
    interpreter.page
}

fn rgb(values: &[f64]) -> u32 {
    let byte = |value: f64| (value.clamp(0.0, 1.0) * 255.0).round() as u32;
    match values {
        [gray] => byte(*gray) * 0x01_0101,
        [red, green, blue] => byte(*red) << 16 | byte(*green) << 8 | byte(*blue),
        [cyan, magenta, yellow, black] => {
            let part = |ink: &f64| byte((1.0 - ink) * (1.0 - black));
            part(cyan) << 16 | part(magenta) << 8 | part(yellow)
        }
        _ => 0,
    }
}

impl Interpreter<'_, '_> {
    fn run(&mut self, content: &[u8], resources: &Dictionary, mut state: State, depth: usize) {
        let file = self.file;
        let fonts = file.inside(resources, "Font");
        let objects = file.inside(resources, "XObject");
        let spaces = file.inside(resources, "ColorSpace");
        let looks = file.inside(resources, "ExtGState");
        let mut lexer = Lexer { data: content, at: 0 };
        let mut held: Vec<Object> = Vec::new();
        let mut stack: Vec<State> = Vec::new();
        let (mut text, mut line): (Matrix, Matrix) = ([1.0, 0.0, 0.0, 1.0, 0.0, 0.0], [1.0, 0.0, 0.0, 1.0, 0.0, 0.0]);
        let mut path: Vec<Vec<(f64, f64)>> = Vec::new();
        let mut curved = false;
        while let Some(object) = lexer.next(false, 0) {
            let Object::Word(word) = object else {
                held.push(object);
                if held.len() > 10_000 {
                    held.clear();
                }
                continue;
            };
            self.drawn += 1;
            if self.drawn > 5_000_000 {
                return;
            }
            let numbers: Vec<f64> = held.iter().filter_map(Object::number).collect();
            let number = |index: usize| numbers.get(index).copied().unwrap_or(0.0);
            match word.as_str() {
                "q" => if stack.len() < 1000 { stack.push(state.clone()); },
                "Q" => if let Some(before) = stack.pop() { state = before; },
                "cm" if numbers.len() >= 6 => state.matrix = joined([number(0), number(1), number(2), number(3), number(4), number(5)], state.matrix),
                "w" => state.line = number(0),
                "gs" => {
                    if let Some(look) = held.first().and_then(Object::name).map(|name| file.inside(&looks, name)) {
                        if let Some(width) = file.number(&look, "LW") {
                            state.line = width;
                        }
                        if let Object::Array(font) = file.get(&look, "Font")
                            && let [font, size] = font.as_slice()
                        {
                            state.font = self.font(font);
                            state.size = size.number().unwrap_or(state.size);
                        }
                    }
                }
                // ---- colours ----
                "g" | "rg" | "k" => (state.fill, state.fill_space) = (rgb(&numbers), numbers.len()),
                "G" | "RG" | "K" => (state.stroke, state.stroke_space) = (rgb(&numbers), numbers.len()),
                "cs" | "CS" => {
                    let count = held.first().map_or(1, |space| self.components(space, &spaces));
                    let black = if count == 4 { rgb(&[0.0, 0.0, 0.0, 1.0]) } else { 0 };
                    if word == "cs" { (state.fill, state.fill_space) = (black, count); } else { (state.stroke, state.stroke_space) = (black, count); }
                }
                "sc" | "scn" | "SC" | "SCN" => {
                    let fill = word.starts_with('s');
                    let space = if fill { state.fill_space } else { state.stroke_space };
                    // One ink of a colour of its own: how much of it there is, as a shade of grey.
                    let color = match (space, numbers.as_slice()) {
                        (0, [amount]) => rgb(&[1.0 - amount]),
                        (_, []) => 0xC0_C0C0,
                        (_, values) => rgb(values),
                    };
                    if fill { state.fill = color; } else { state.stroke = color; }
                }
                // ---- paths ----
                "m" => path.push(vec![moved(state.matrix, number(0), number(1))]),
                "l" => match path.last_mut() {
                    Some(part) => part.push(moved(state.matrix, number(0), number(1))),
                    None => path.push(vec![moved(state.matrix, number(0), number(1))]),
                },
                "c" | "v" | "y" => {
                    curved = true;
                    if let Some(part) = path.last_mut() && let Some(from) = part.last().copied() {
                        let point = |index: usize| moved(state.matrix, number(index), number(index + 1));
                        let [first, second, to] = match word.as_str() {
                            "c" => [point(0), point(2), point(4)],
                            "v" => [from, point(0), point(2)],
                            _ => [point(0), point(2), point(2)],
                        };
                        // Points on the way, so the box of the path holds the curve.
                        for step in [0.25, 0.5, 0.75, 1.0f64] {
                            let back = 1.0 - step;
                            let on = |from: f64, first: f64, second: f64, to: f64| {
                                back.powi(3) * from + 3.0 * back * back * step * first + 3.0 * back * step * step * second + step.powi(3) * to
                            };
                            part.push((on(from.0, first.0, second.0, to.0), on(from.1, first.1, second.1, to.1)));
                        }
                    }
                }
                "h" => if let Some(part) = path.last_mut() && let Some(first) = part.first().copied() { part.push(first); },
                "re" => {
                    let (x, y, width, height) = (number(0), number(1), number(2), number(3));
                    path.push([(x, y), (x + width, y), (x + width, y + height), (x, y + height), (x, y)].iter().map(|(x, y)| moved(state.matrix, *x, *y)).collect());
                }
                "n" => { path.clear(); curved = false; }
                "S" | "s" | "f" | "F" | "f*" | "B" | "B*" | "b" | "b*" => {
                    if matches!(word.as_str(), "s" | "b" | "b*") {
                        for part in &mut path {
                            if let Some(first) = part.first().copied() { part.push(first); }
                        }
                    }
                    if curved {
                        let stroked = !matches!(word.as_str(), "f" | "F" | "f*");
                        let color = if stroked { state.stroke } else { state.fill };
                        // White on the white page is not seen.
                        if color != 0xFF_FFFF || (state.fill != 0xFF_FFFF && !matches!(word.as_str(), "S" | "s")) {
                            self.bent(&path.concat(), color, stroked.then_some(state.line.max(0.1)));
                        }
                    } else {
                        if !matches!(word.as_str(), "S" | "s") {
                            self.filled(&path, state.fill);
                        }
                        if !matches!(word.as_str(), "f" | "F" | "f*") {
                            let grow = (state.matrix[0].hypot(state.matrix[1]) + state.matrix[2].hypot(state.matrix[3])) / 2.0;
                            self.stroked(&path, state.stroke, (state.line * grow).max(0.1));
                        }
                    }
                    path.clear();
                    curved = false;
                }
                // ---- letters ----
                "BT" => (text, line) = ([1.0, 0.0, 0.0, 1.0, 0.0, 0.0], [1.0, 0.0, 0.0, 1.0, 0.0, 0.0]),
                "Tf" => {
                    if let Some(font) = held.first().and_then(Object::name).and_then(|name| fonts.get(name)) {
                        state.font = self.font(font);
                    }
                    state.size = number(0);
                }
                "Tc" => state.letter_gap = number(0),
                "Tw" => state.word_gap = number(0),
                "Tz" => state.scale = number(0) / 100.0,
                "TL" => state.leading = number(0),
                "Ts" => state.rise = number(0),
                "Tr" => state.hidden = number(0) == 3.0,
                "Td" | "TD" => {
                    if word == "TD" { state.leading = -number(1); }
                    line = joined([1.0, 0.0, 0.0, 1.0, number(0), number(1)], line);
                    text = line;
                }
                "Tm" if numbers.len() >= 6 => {
                    line = [number(0), number(1), number(2), number(3), number(4), number(5)];
                    text = line;
                }
                "T*" | "'" | "\"" => {
                    if word == "\"" { (state.word_gap, state.letter_gap) = (number(0), number(1)); }
                    line = joined([1.0, 0.0, 0.0, 1.0, 0.0, -state.leading], line);
                    text = line;
                    if let Some(Object::Text(shown)) = held.last() { self.show(shown, &state, &mut text); }
                }
                "Tj" => if let Some(Object::Text(shown)) = held.last() { self.show(shown, &state, &mut text); },
                "TJ" => if let Some(Object::Array(parts)) = held.last() {
                    for part in parts {
                        match part {
                            Object::Text(shown) => self.show(shown, &state, &mut text),
                            Object::Number(back) => text = joined([1.0, 0.0, 0.0, 1.0, -back / 1000.0 * state.size * state.scale, 0.0], text),
                            _ => {}
                        }
                    }
                },
                // ---- pictures and forms ----
                "Do" => {
                    if let Some(object) = held.first().and_then(Object::name).and_then(|name| objects.get(name)).map(|object| file.resolve(object)) {
                        self.object(&object, resources, &state, depth);
                    }
                }
                "BI" => {
                    let mut look = Dictionary::new();
                    while let Some(Object::Name(name)) = lexer.next(false, 0) {
                        let Some(value) = lexer.next(false, 0) else { break };
                        look.insert(name, value);
                    }
                    // "ID", one blank, the bytes, and "EI" on its own.
                    let start = (lexer.at + 1).min(content.len());
                    let mut end = start;
                    while let Some(found) = find(content, end, b"EI") {
                        end = found + 2;
                        if found > start && blank(content[found - 1]) && content.get(end).is_none_or(|byte| blank(*byte)) {
                            break;
                        }
                    }
                    lexer.at = if end == start { content.len() } else { end };
                    self.place(&state, None);
                }
                _ => {}
            }
            held.clear();
        }
    }

    /// How many numbers a colour in `space` has; 0 for one ink of its own.
    fn components(&self, space: &Object, spaces: &Dictionary) -> usize {
        let space = match space {
            Object::Name(name) if spaces.contains_key(name) => self.file.get(spaces, name),
            space => self.file.resolve(space),
        };
        match &space {
            Object::Name(name) => match name.as_str() { "DeviceRGB" | "RGB" => 3, "DeviceCMYK" | "CMYK" => 4, _ => 1 },
            Object::Array(parts) => match parts.first().and_then(Object::name) {
                Some("ICCBased") => parts.get(1).map(|profile| self.file.resolve(profile)).and_then(|profile| self.file.number(profile.dictionary()?, "N")).unwrap_or(3.0) as usize,
                Some("CalRGB" | "Lab") => 3,
                Some("Separation") => 0,
                _ => 1,
            },
            _ => 1,
        }
    }

    fn filled(&mut self, path: &[Vec<(f64, f64)>], color: u32) {
        for part in path.iter().filter(|part| part.len() >= 3) {
            let (mut left, mut top, mut right, mut bottom) = (f64::MAX, f64::MAX, f64::MIN, f64::MIN);
            for (x, y) in part {
                (left, top, right, bottom) = (left.min(*x), top.min(*y), right.max(*x), bottom.max(*y));
            }
            // Only boxes that lie straight: every point is at a corner.
            let straight = part.iter().all(|(x, y)| ((x - left).abs() < 0.5 || (x - right).abs() < 0.5) && ((y - top).abs() < 0.5 || (y - bottom).abs() < 0.5));
            if straight {
                self.page.shapes.push(Shape { left, top, right, bottom, color, stroke: None });
            } else if color != 0xFF_FFFF {
                self.bent(part, color, None);
            }
        }
    }

    /// Notes where a curve or a slanted line lies.
    fn bent(&mut self, points: &[(f64, f64)], color: u32, stroke: Option<f64>) {
        let (mut left, mut top, mut right, mut bottom) = (f64::MAX, f64::MAX, f64::MIN, f64::MIN);
        for (x, y) in points {
            (left, top, right, bottom) = (left.min(*x), top.min(*y), right.max(*x), bottom.max(*y));
        }
        let (left, top) = (left.max(0.0), top.max(0.0));
        let (right, bottom) = (right.min(self.page.width), bottom.min(self.page.height));
        if right >= left && bottom >= top && self.page.curves.len() < 200_000 {
            self.page.curves.push(Shape { left, top, right, bottom, color, stroke });
        }
    }

    fn stroked(&mut self, path: &[Vec<(f64, f64)>], color: u32, width: f64) {
        for pair in path.iter().flat_map(|part| part.windows(2)) {
            let ((x1, y1), (x2, y2)) = (pair[0], pair[1]);
            if (x1 - x2).abs() > 0.5 && (y1 - y2).abs() > 0.5 {
                self.bent(&[pair[0], pair[1]], color, Some(width));
            } else {
                self.page.shapes.push(Shape { left: x1.min(x2), top: y1.min(y2), right: x1.max(x2), bottom: y1.max(y2), color, stroke: Some(width) });
            }
        }
    }

    fn object(&mut self, object: &Object, resources: &Dictionary, state: &State, depth: usize) {
        let Some(dictionary) = object.dictionary() else { return };
        match self.file.get(dictionary, "Subtype").name() {
            Some("Form") if depth < 12 => {
                let Some(content) = self.file.stream(object) else { return };
                let matrix = self.file.numbers(dictionary.get("Matrix").unwrap_or(&Object::Null));
                let mut inner = state.clone();
                if let [a, b, c, d, e, f] = matrix.as_slice() {
                    inner.matrix = joined([*a, *b, *c, *d, *e, *f], inner.matrix);
                }
                let own = if dictionary.contains_key("Resources") { self.file.inside(dictionary, "Resources") } else { resources.clone() };
                self.run(&content, &own, inner, depth + 1);
            }
            Some("Image") => {
                let filters = self.file.filters(dictionary);
                // A JPEG that stands as it is: no mask, no CMYK, upright.
                let plain = filters.len() == 1 && matches!(filters[0].0.as_str(), "DCTDecode" | "DCT") && !dictionary.contains_key("SMask") && !dictionary.contains_key("Mask")
                    && !dictionary.contains_key("Decode") && self.components(dictionary.get("ColorSpace").unwrap_or(&Object::Null), &Dictionary::new()) != 4;
                let jpeg = match object {
                    Object::Stream(look, start, end) if plain => self.file.opened(look, *start, *end).filter(|data| data.starts_with(&[0xFF, 0xD8])),
                    _ => None,
                };
                self.place(state, jpeg);
            }
            _ => {}
        }
    }

    /// Puts a picture where the unit square lies.
    fn place(&mut self, state: &State, jpeg: Option<Vec<u8>>) {
        let matrix = state.matrix;
        let corners = [(0.0, 0.0), (1.0, 0.0), (0.0, 1.0), (1.0, 1.0)].map(|(x, y)| moved(matrix, x, y));
        let side = |pick: fn(&(f64, f64)) -> f64| {
            let (least, most) = corners.iter().map(pick).fold((f64::MAX, f64::MIN), |(least, most), value| (least.min(value), most.max(value)));
            (least, most)
        };
        let ((left, right), (top, bottom)) = (side(|point| point.0), side(|point| point.1));
        let (left, right) = (left.max(0.0), right.min(self.page.width));
        let (top, bottom) = (top.max(0.0), bottom.min(self.page.height));
        if right - left < 2.0 || bottom - top < 2.0 {
            return;
        }
        // Turned or mirrored pictures are taken from the drawn page.
        let upright = matrix[1].abs() < 0.01 && matrix[2].abs() < 0.01 && matrix[0] > 0.0 && matrix[3] < 0.0;
        self.page.pictures.push(Placed { left, top, right, bottom, jpeg: jpeg.filter(|_| upright) });
    }

    fn show(&mut self, shown: &[u8], state: &State, text: &mut Matrix) {
        let Some(font) = state.font.clone() else { return };
        for (length, code, letters) in font.codes(shown) {
            let whole = joined([state.size * state.scale, 0.0, 0.0, state.size, 0.0, state.rise], joined(*text, state.matrix));
            let advance = font.width(code) / 1000.0;
            let gap = state.letter_gap + if length == 1 && code == 32 { state.word_gap } else { 0.0 };
            let (x, y) = (whole[4], whole[5]);
            let size = whole[2].hypot(whole[3]);
            // Upright letters only: text on its side belongs to drawings.
            let upright = whole[0] > 0.0 && whole[1].abs() < whole[0] * 0.2;
            if upright && !state.hidden && !letters.is_empty() && size > 0.5 && x > -5.0 && x < self.page.width + 5.0 && y > -5.0 && y < self.page.height + 20.0 {
                let shown: String = letters.chars().filter(|letter| !letter.is_control() && *letter != '\u{FFFD}').map(|letter| if letter == '\u{A0}' { ' ' } else { letter }).collect();
                if !shown.is_empty() {
                    self.page.glyphs.push(Glyph { text: shown, x, y, width: whole[0] * advance, size, font: font.look, color: state.fill });
                }
            }
            *text = joined([1.0, 0.0, 0.0, 1.0, (advance * state.size + gap) * state.scale, 0.0], *text);
        }
    }

    fn font(&mut self, object: &Object) -> Option<Rc<Font>> {
        let key = match object {
            Object::Reference(id) => Some(id.to_string()),
            _ => None,
        };
        if let Some(known) = key.as_ref().and_then(|key| self.fonts.get(key)) {
            return Some(known.clone());
        }
        let font = Rc::new(self.read_font(&self.file.resolve(object))?);
        if let Some(key) = key {
            self.fonts.insert(key, font.clone());
        }
        Some(font)
    }

    fn read_font(&mut self, object: &Object) -> Option<Font> {
        let file = self.file;
        let dictionary = object.dictionary()?;
        let composite = file.get(dictionary, "Subtype").name() == Some("Type0");
        let child = match file.get(dictionary, "DescendantFonts") {
            Object::Array(fonts) => fonts.first().and_then(|font| file.resolve(font).dictionary().cloned()),
            _ => None,
        };
        let owner = child.as_ref().unwrap_or(dictionary);
        let descriptor = file.inside(owner, "FontDescriptor");
        let base = file.get(dictionary, "BaseFont").name().or(file.get(&descriptor, "FontName").name()).unwrap_or_default().to_owned();
        // "ABCDEF+Name,Bold"
        let full = base.split_once('+').filter(|(tag, _)| tag.len() == 6).map_or(base.as_str(), |(_, name)| name);
        let lower = full.to_ascii_lowercase();
        let flags = file.number(&descriptor, "Flags").unwrap_or(0.0) as u32;
        let heavy = file.number(&descriptor, "FontWeight").is_some_and(|weight| weight >= 600.0) || file.number(&descriptor, "StemV").is_some_and(|stem| stem >= 140.0);
        let look = FontLook {
            name: family(full), bold: lower.contains("bold") || lower.contains("heavy") || lower.contains("black") || flags & 1 << 18 != 0 || heavy,
            italic: lower.contains("italic") || lower.contains("oblique") || flags & 1 << 6 != 0,
        };
        self.looks.push(look);
        let mut font = Font {
            look: self.looks.len() - 1, coding: Coding::Single, unicode: dictionary.get("ToUnicode").and_then(|table| file.stream(table)).map(|table| unicode_table(&table)).unwrap_or_default(),
            letters: HashMap::new(), widths: HashMap::new(), usual_width: 1000.0,
        };
        if composite {
            let encoding = file.get(dictionary, "Encoding");
            let encoding = encoding.name().unwrap_or("Identity-H");
            font.coding = if encoding.contains("UCS2") || encoding.contains("UTF16") { Coding::Wide }
                else if encoding.starts_with("KSC") { Coding::Page(949) }
                else if encoding.contains("RKSJ") { Coding::Page(932) }
                else if encoding.starts_with("GB") { Coding::Page(936) }
                else if encoding.starts_with("ETen") || encoding.starts_with("B5") { Coding::Page(950) } else { Coding::Pair };
            font.usual_width = file.number(owner, "DW").unwrap_or(1000.0);
            // Widths are by glyph number, which a code is only where the encoding is the identity.
            if font.coding == Coding::Pair && let Object::Array(parts) = file.get(owner, "W") {
                let mut parts = parts.iter().map(|part| file.resolve(part));
                while let Some(Object::Number(first)) = parts.next() {
                    match parts.next() {
                        Some(Object::Array(widths)) => {
                            for (index, width) in widths.iter().enumerate() {
                                font.widths.insert(first as u32 + index as u32, file.resolve(width).number().unwrap_or(1000.0));
                            }
                        }
                        Some(Object::Number(last)) => {
                            let width = parts.next().and_then(|width| width.number()).unwrap_or(1000.0);
                            for code in (first as u32..=last as u32).take(65_536) {
                                font.widths.insert(code, width);
                            }
                        }
                        _ => break,
                    }
                }
            }
            return Some(font);
        }
        let first = file.number(dictionary, "FirstChar").unwrap_or(0.0).max(0.0) as u32;
        // A Type 3 font's widths are in its own units.
        let unit = if file.get(dictionary, "Subtype").name() == Some("Type3") {
            file.numbers(dictionary.get("FontMatrix").unwrap_or(&Object::Null)).first().map_or(1.0, |scale| scale.abs() * 1000.0)
        } else {
            1.0
        };
        for (index, width) in file.numbers(dictionary.get("Widths").unwrap_or(&Object::Null)).into_iter().enumerate() {
            font.widths.insert(first + index as u32, width * unit);
        }
        font.usual_width = file.number(&descriptor, "MissingWidth").filter(|width| *width > 0.0).unwrap_or(if lower.contains("courier") { 600.0 } else { 520.0 });
        for code in 32..256u32 {
            let page = if matches!(file.get(dictionary, "Encoding").name(), Some("MacRomanEncoding")) { 10_000 } else { 1252 };
            if let Some(letter) = codepage::decode(page, &[code as u8]).and_then(|text| text.chars().next()) {
                font.letters.insert(code, letter);
            }
        }
        if let Object::Array(differences) = file.get(&file.inside(dictionary, "Encoding"), "Differences") {
            let mut code = 0;
            for item in &differences {
                match file.resolve(item) {
                    Object::Number(number) => code = number.max(0.0) as u32,
                    Object::Name(name) => {
                        if let Some(letter) = named_glyph(&name) { font.letters.insert(code, letter); }
                        code += 1;
                    }
                    _ => {}
                }
            }
        }
        Some(font)
    }
}

/// The family a PostScript font name belongs to, as Windows lists it.
fn family(name: &str) -> String {
    let plain = name.split([',', '-']).next().unwrap_or(name);
    let mut plain = plain.to_owned();
    for end in ["PSMT", "MT", "Bold", "Regular", "Italic", "Light"] {
        if let Some(rest) = plain.strip_suffix(end).filter(|rest| rest.len() > 2) {
            plain = rest.to_owned();
        }
    }
    match plain.to_ascii_lowercase().as_str() {
        "malgungothic" => "맑은 고딕".into(),
        "batang" => "바탕".into(),
        "batangche" => "바탕체".into(),
        "dotum" => "돋움".into(),
        "dotumche" => "돋움체".into(),
        "gulim" => "굴림".into(),
        "gulimche" => "굴림체".into(),
        "gungsuh" => "궁서".into(),
        "hcrbatang" => "함초롬바탕".into(),
        "hcrdotum" => "함초롬돋움".into(),
        "nanumgothic" | "nanumgothicotf" => "나눔고딕".into(),
        "nanummyeongjo" => "나눔명조".into(),
        "timesnewroman" | "times" => "Times New Roman".into(),
        "arial" | "helvetica" => "Arial".into(),
        "couriernew" | "courier" => "Courier New".into(),
        "" => "함초롬바탕".into(),
        _ => plain,
    }
}
