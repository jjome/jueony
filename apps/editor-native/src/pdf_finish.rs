//! What PDF로 저장하기's 저장 설정 adds to the engine's PDF: 문서 정보, 책갈피, 그림 품질, 열기 암호
//! and 사용 권한, the PDF version, PDF/A, and the 인쇄 워터마크. It reads and rewrites only the
//! plain object layout that Jueony's own PDF writer produces (one cross-reference table, direct
//! stream lengths), not any PDF.

use std::collections::BTreeMap;
use std::ops::Range;

use crate::pdf_lock::{PdfLock, encrypt_data, encrypt_strings, random};
use crate::wic_encode::{PictureColours, PictureFormat};

/// One indirect object: its value, and its data when it is a stream.
#[derive(Clone, Debug, Default)]
struct PdfObject {
    value: Vec<u8>,
    stream: Option<Vec<u8>>,
}

#[derive(Clone, Debug)]
pub(crate) struct PdfFile {
    objects: BTreeMap<i32, PdfObject>,
    root: i32,
    info: Option<i32>,
    version: &'static str,
}

pub(crate) fn damaged() -> String {
    "만든 PDF의 구조를 읽을 수 없습니다.".to_owned()
}

fn blank(byte: u8) -> bool {
    matches!(byte, b' ' | b'\t' | b'\r' | b'\n' | 0x0c | 0)
}

fn delimiter(byte: u8) -> bool {
    matches!(byte, b'(' | b')' | b'<' | b'>' | b'[' | b']' | b'{' | b'}' | b'/' | b'%')
}

fn skip_blanks(bytes: &[u8], mut at: usize) -> usize {
    while bytes.get(at).is_some_and(|byte| blank(*byte)) {
        at += 1;
    }
    at
}

/// Where the value starting at `at` ends; a reference `3 0 R` counts as one value.
pub(crate) fn value_end(bytes: &[u8], at: usize) -> Option<usize> {
    let at = skip_blanks(bytes, at);
    match *bytes.get(at)? {
        b'<' if bytes.get(at + 1) == Some(&b'<') => {
            let mut next = skip_blanks(bytes, at + 2);
            while !bytes.get(next..)?.starts_with(b">>") {
                next = skip_blanks(bytes, value_end(bytes, next)?);
            }
            Some(next + 2)
        }
        b'<' => Some(at + bytes[at..].iter().position(|byte| *byte == b'>')? + 1),
        b'[' => {
            let mut next = skip_blanks(bytes, at + 1);
            while *bytes.get(next)? != b']' {
                next = skip_blanks(bytes, value_end(bytes, next)?);
            }
            Some(next + 1)
        }
        b'(' => {
            let (mut depth, mut next) = (0_i32, at);
            loop {
                match *bytes.get(next)? {
                    b'\\' => next += 1,
                    b'(' => depth += 1,
                    b')' => {
                        depth -= 1;
                        if depth == 0 {
                            return Some(next + 1);
                        }
                    }
                    _ => {}
                }
                next += 1;
            }
        }
        b'/' => Some(word_end(bytes, at + 1)),
        byte if !delimiter(byte) => {
            let end = word_end(bytes, at);
            if bytes[at..end].iter().all(u8::is_ascii_digit) {
                let second = skip_blanks(bytes, end);
                let second_end = word_end(bytes, second);
                let third = skip_blanks(bytes, second_end);
                if second_end > second && bytes[second..second_end].iter().all(u8::is_ascii_digit)
                    && bytes.get(third) == Some(&b'R') && word_end(bytes, third) == third + 1
                {
                    return Some(third + 1);
                }
            }
            (end > at).then_some(end)
        }
        _ => None,
    }
}

fn word_end(bytes: &[u8], mut next: usize) -> usize {
    while bytes.get(next).is_some_and(|byte| !blank(*byte) && !delimiter(*byte)) {
        next += 1;
    }
    next
}

/// The keys of a dictionary with where each value stands.
fn entries(dictionary: &[u8]) -> Option<Vec<(Vec<u8>, Range<usize>)>> {
    let start = skip_blanks(dictionary, 0);
    if !dictionary.get(start..)?.starts_with(b"<<") {
        return None;
    }
    let mut found = Vec::new();
    let mut at = skip_blanks(dictionary, start + 2);
    while !dictionary.get(at..)?.starts_with(b">>") {
        if *dictionary.get(at)? != b'/' {
            return None;
        }
        let name_end = value_end(dictionary, at)?;
        let value = skip_blanks(dictionary, name_end);
        let end = value_end(dictionary, value)?;
        found.push((dictionary[at + 1..name_end].to_vec(), value..end));
        at = skip_blanks(dictionary, end);
    }
    Some(found)
}

fn get<'a>(dictionary: &'a [u8], key: &str) -> Option<&'a [u8]> {
    entries(dictionary)?.into_iter().find(|(name, _)| name == key.as_bytes()).map(|(_, range)| &dictionary[range])
}

fn is(dictionary: &[u8], key: &str, value: &[u8]) -> bool {
    get(dictionary, key).is_some_and(|found| found == value)
}

/// Puts `key` with `value` into a dictionary, in place of one it has.
fn set(dictionary: &mut Vec<u8>, key: &str, value: &[u8]) -> Result<(), String> {
    let found = entries(dictionary).ok_or_else(damaged)?;
    if let Some((_, range)) = found.into_iter().find(|(name, _)| name == key.as_bytes()) {
        dictionary.splice(range, value.iter().copied());
        return Ok(());
    }
    let start = skip_blanks(dictionary, 0) + 2;
    let mut added = format!(" /{key} ").into_bytes();
    added.extend_from_slice(value);
    added.push(b' ');
    dictionary.splice(start..start, added);
    Ok(())
}

fn reference(value: &[u8]) -> Option<i32> {
    let text = std::str::from_utf8(value).ok()?;
    let mut parts = text.split_ascii_whitespace();
    let number = parts.next()?.parse().ok()?;
    (parts.next() == Some("0") && parts.next() == Some("R")).then_some(number)
}

fn number(value: &[u8]) -> Option<f64> {
    std::str::from_utf8(value).ok()?.trim().parse().ok()
}

/// A text string as PDF keeps one: hexadecimal UTF-16 with its byte-order mark.
fn text_string(text: &str) -> Vec<u8> {
    let mut out = b"<FEFF".to_vec();
    for unit in text.encode_utf16() {
        out.extend(format!("{unit:04X}").bytes());
    }
    out.push(b'>');
    out
}

pub(crate) fn hex_string(bytes: &[u8]) -> Vec<u8> {
    let mut out = vec![b'<'];
    for byte in bytes {
        out.extend(format!("{byte:02X}").bytes());
    }
    out.push(b'>');
    out
}

impl PdfFile {
    /// Reads the PDF Jueony's writer made.
    pub(crate) fn parse(bytes: &[u8]) -> Result<Self, String> {
        Self::read(bytes).ok_or_else(damaged)
    }

    fn read(bytes: &[u8]) -> Option<Self> {
        let start = bytes.windows(9).rposition(|part| part == b"startxref")? + 9;
        let start = skip_blanks(bytes, start);
        let end = start + bytes[start..].iter().position(|byte| !byte.is_ascii_digit())?;
        let table: usize = std::str::from_utf8(&bytes[start..end]).ok()?.parse().ok()?;
        if !bytes.get(table..)?.starts_with(b"xref") {
            return None;
        }
        let trailer_at = table + bytes[table..].windows(7).position(|part| part == b"trailer")?;
        let trailer_start = skip_blanks(bytes, trailer_at + 7);
        let trailer = &bytes[trailer_start..value_end(bytes, trailer_start)?];
        let mut words = std::str::from_utf8(&bytes[table + 4..trailer_at]).ok()?.split_ascii_whitespace();
        let mut objects = BTreeMap::new();
        while let Some(first) = words.next() {
            let first: i32 = first.parse().ok()?;
            let count: i32 = words.next()?.parse().ok()?;
            for id in first..first + count {
                let offset: usize = words.next()?.parse().ok()?;
                let _generation = words.next()?;
                if words.next()? != "n" {
                    continue;
                }
                let header = format!("{id} 0 obj");
                if !bytes.get(offset..)?.starts_with(header.as_bytes()) {
                    return None;
                }
                let value = skip_blanks(bytes, offset + header.len());
                let end = value_end(bytes, value)?;
                let mut object = PdfObject { value: bytes[value..end].to_vec(), stream: None };
                let after = skip_blanks(bytes, end);
                if bytes[after..].starts_with(b"stream") {
                    let mut data = after + 6;
                    if bytes.get(data) == Some(&b'\r') {
                        data += 1;
                    }
                    data += 1;
                    let length = number(get(&object.value, "Length")?)? as usize;
                    object.stream = Some(bytes.get(data..data + length)?.to_vec());
                }
                objects.insert(id, object);
            }
        }
        Some(Self {
            root: reference(get(trailer, "Root")?)?, info: get(trailer, "Info").and_then(reference), objects, version: "1.7",
        })
    }

    fn add(&mut self, object: PdfObject) -> i32 {
        let id = self.objects.last_key_value().map_or(1, |(id, _)| id + 1);
        self.objects.insert(id, object);
        id
    }

    fn add_value(&mut self, value: impl Into<Vec<u8>>) -> i32 {
        self.add(PdfObject { value: value.into(), stream: None })
    }

    fn add_stream(&mut self, dictionary: &str, data: Vec<u8>) -> i32 {
        self.add(PdfObject { value: format!("<< {dictionary} /Length {} >>", data.len()).into_bytes(), stream: Some(data) })
    }

    fn root_mut(&mut self) -> Result<&mut Vec<u8>, String> {
        self.objects.get_mut(&self.root).map(|object| &mut object.value).ok_or_else(damaged)
    }

    /// The page objects in order.
    fn pages(&self) -> Result<Vec<i32>, String> {
        let tree = self.objects.get(&self.root).and_then(|root| get(&root.value, "Pages")).and_then(reference).ok_or_else(damaged)?;
        let mut out = Vec::new();
        self.collect_pages(tree, 0, &mut out).ok_or_else(damaged)?;
        Ok(out)
    }

    fn collect_pages(&self, id: i32, depth: u8, out: &mut Vec<i32>) -> Option<()> {
        let value = &self.objects.get(&id)?.value;
        match get(value, "Kids") {
            Some(kids) if depth < 32 => {
                let mut at = skip_blanks(kids, 1);
                while kids.get(at).is_some_and(|byte| *byte != b']') {
                    let end = value_end(kids, at)?;
                    self.collect_pages(reference(&kids[at..end])?, depth + 1, out)?;
                    at = skip_blanks(kids, end);
                }
            }
            _ => out.push(id),
        }
        Some(())
    }

    /// A page's width and height in points.
    fn page_size(&self, page: i32) -> Result<(f64, f64), String> {
        let media = self.objects.get(&page).and_then(|object| get(&object.value, "MediaBox")).ok_or_else(damaged)?;
        let text = std::str::from_utf8(media).map_err(|_| damaged())?;
        let sides: Vec<f64> = text.trim_matches(['[', ']']).split_ascii_whitespace().filter_map(|side| side.parse().ok()).collect();
        match sides.as_slice() {
            [left, bottom, right, top] => Ok((right - left, top - bottom)),
            _ => Err(damaged()),
        }
    }

    /// Writes the file; with `lock` every string and stream is encrypted.
    pub(crate) fn finish(mut self, lock: Option<&PdfLock>) -> Result<Vec<u8>, String> {
        let mut identifier = [0_u8; 16];
        random(&mut identifier)?;
        let mut encrypt = None;
        if let Some(lock) = lock {
            let (dictionary, key) = lock.dictionary()?;
            for object in self.objects.values_mut() {
                object.value = encrypt_strings(&object.value, &key)?;
                if let Some(data) = &mut object.stream {
                    *data = encrypt_data(data, &key)?;
                    let length = data.len().to_string();
                    set(&mut object.value, "Length", length.as_bytes())?;
                }
            }
            encrypt = Some(self.add_value(dictionary));
            self.version = "1.7";
        }
        let mut out = format!("%PDF-{}\n", self.version).into_bytes();
        out.extend(b"%\xE2\xE3\xCF\xD3\n");
        let mut offsets = BTreeMap::new();
        for (id, object) in &self.objects {
            offsets.insert(*id, out.len());
            out.extend(format!("{id} 0 obj\n").bytes());
            out.extend(&object.value);
            if let Some(data) = &object.stream {
                out.extend(b"\nstream\n");
                out.extend(data);
                out.extend(b"\nendstream");
            }
            out.extend(b"\nendobj\n");
        }
        let table = out.len();
        let size = self.objects.last_key_value().map_or(1, |(id, _)| id + 1);
        let free: Vec<i32> = (0..size).filter(|id| !offsets.contains_key(id)).collect();
        out.extend(format!("xref\n0 {size}\n").bytes());
        for id in 0..size {
            match offsets.get(&id) {
                Some(offset) => out.extend(format!("{offset:010} 00000 n\r\n").bytes()),
                None => {
                    let next = free.iter().copied().find(|other| *other > id).unwrap_or(0);
                    out.extend(format!("{next:010} {} f\r\n", if id == 0 { "65535" } else { "00001" }).bytes());
                }
            }
        }
        let id = String::from_utf8(hex_string(&identifier)).unwrap_or_default();
        out.extend(format!("trailer\n<< /Size {size} /Root {} 0 R", self.root).bytes());
        if let Some(info) = self.info {
            out.extend(format!(" /Info {info} 0 R").bytes());
        }
        if let Some(encrypt) = encrypt {
            out.extend(format!(" /Encrypt {encrypt} 0 R").bytes());
        }
        out.extend(format!(" /ID [{id} {id}] >>\nstartxref\n{table}\n%%EOF\n").bytes());
        Ok(out)
    }

    /// The version the file states: "1.4" to "1.7".
    pub(crate) fn set_version(&mut self, version: &'static str) {
        self.version = version;
    }

    /// 문서 정보: 제목, 지은이, 주제, 키워드 and the moment it was made, in the information
    /// dictionary and as XMP.
    pub(crate) fn set_information(&mut self, information: &PdfInformation, archive: bool) -> Result<(), String> {
        let stamp = information.stamp();
        let mut value = b"<< /Producer (Jueony) /Creator (Jueony)".to_vec();
        let texts = [
            ("Title", &information.title), ("Author", &information.author), ("Subject", &information.subject), ("Keywords", &information.keywords),
        ];
        for (key, text) in texts {
            if !text.trim().is_empty() {
                value.extend(format!(" /{key} ").bytes());
                value.extend(text_string(text));
            }
        }
        value.extend(format!(" /CreationDate ({stamp}) /ModDate ({stamp}) >>").bytes());
        match self.info.filter(|id| self.objects.contains_key(id)) {
            Some(id) => {
                self.objects.insert(id, PdfObject { value, stream: None });
            }
            None => self.info = Some(self.add_value(value)),
        }
        let metadata = self.add_stream("/Type /Metadata /Subtype /XML", information.xmp(archive).into_bytes());
        set(self.root_mut()?, "Metadata", format!("{metadata} 0 R").as_bytes())
    }

    /// PDF/A-2b: the colour the numbers stand for, links that print, and no version above 1.7.
    pub(crate) fn mark_archive(&mut self) -> Result<(), String> {
        let profile = miniz_oxide::deflate::compress_to_vec_zlib(&srgb_profile(), 9);
        let profile = self.add_stream("/N 3 /Filter /FlateDecode", profile);
        let intent = self.add_value(format!(
            "<< /Type /OutputIntent /S /GTS_PDFA1 /OutputConditionIdentifier (sRGB) /Info (sRGB) /DestOutputProfile {profile} 0 R >>"
        ));
        set(self.root_mut()?, "OutputIntents", format!("[{intent} 0 R]").as_bytes())?;
        for object in self.objects.values_mut().filter(|object| object.stream.is_none()) {
            if is(&object.value, "Subtype", b"/Link") {
                set(&mut object.value, "F", b"4")?;
            }
        }
        self.version = "1.7";
        Ok(())
    }

    /// 책갈피 from the outline paragraphs; `open` shows them when the file opens.
    pub(crate) fn add_bookmarks(&mut self, bookmarks: &[PdfBookmark], open: bool) -> Result<(), String> {
        let pages = self.pages()?;
        let kept: Vec<&PdfBookmark> = bookmarks.iter().filter(|mark| mark.page < pages.len() && !mark.title.trim().is_empty()).collect();
        if kept.is_empty() {
            return Ok(());
        }
        let top = self.add_value(b"<< >>".to_vec());
        let id = |index: usize| top + 1 + index as i32;
        // The nearest earlier entry of a higher level holds each entry.
        let mut parents: Vec<Option<usize>> = Vec::new();
        let mut path: Vec<usize> = Vec::new();
        for (index, mark) in kept.iter().enumerate() {
            while path.last().is_some_and(|last| kept[*last].level >= mark.level) {
                path.pop();
            }
            parents.push(path.last().copied());
            path.push(index);
        }
        let mut family: BTreeMap<Option<usize>, Vec<usize>> = BTreeMap::new();
        for (index, parent) in parents.iter().enumerate() {
            family.entry(*parent).or_default().push(index);
        }
        let mut values = Vec::new();
        for (index, mark) in kept.iter().enumerate() {
            let page = pages[mark.page];
            let height = self.page_size(page)?.1;
            let siblings = &family[&parents[index]];
            let place = siblings.iter().position(|other| *other == index).unwrap_or(0);
            let mut value = b"<< /Title ".to_vec();
            value.extend(text_string(mark.title.trim()));
            value.extend(format!(
                " /Parent {} 0 R /Dest [{page} 0 R /XYZ 0 {:.2} null]", parents[index].map_or(top, id), (height - mark.top).clamp(0.0, height)
            ).bytes());
            if place > 0 {
                value.extend(format!(" /Prev {} 0 R", id(siblings[place - 1])).bytes());
            }
            if let Some(next) = siblings.get(place + 1) {
                value.extend(format!(" /Next {} 0 R", id(*next)).bytes());
            }
            if let Some(own) = family.get(&Some(index)) {
                value.extend(format!(" /First {} 0 R /Last {} 0 R /Count -{}", id(own[0]), id(own[own.len() - 1]), own.len()).bytes());
            }
            value.extend(b" >>");
            values.push(value);
        }
        let outer = &family[&None];
        let value = format!("<< /Type /Outlines /First {} 0 R /Last {} 0 R /Count {} >>", id(outer[0]), id(outer[outer.len() - 1]), outer.len());
        self.objects.insert(top, PdfObject { value: value.into_bytes(), stream: None });
        for value in values {
            self.add_value(value);
        }
        set(self.root_mut()?, "Outlines", format!("{top} 0 R").as_bytes())?;
        if open {
            set(self.root_mut()?, "PageMode", b"/UseOutlines")?;
        }
        Ok(())
    }

    /// 그림 품질: stores every colour or grey picture as JPEG where that is smaller, its longer
    /// side cut to `limit` pixels (0: not cut).
    pub(crate) fn reduce_pictures(&mut self, quality: u8, limit: u32) -> Result<(), String> {
        let masks: Vec<i32> = self.objects.values().filter_map(|object| get(&object.value, "SMask").and_then(reference)).collect();
        for (id, object) in &mut self.objects {
            if masks.contains(id) || !is(&object.value, "Subtype", b"/Image") {
                continue;
            }
            let Some((width, height, grey, pixels)) = object.pixels() else { continue };
            let (pixels, w, h) = shrink(pixels, width, height, limit);
            let colours = if grey { PictureColours::Grey } else { PictureColours::Colour };
            let Ok(jpeg) = crate::wic_encode::encode(PictureFormat::Jpeg, colours, w, h, &pixels, 96.0, quality) else { continue };
            if jpeg.len() >= object.stream.as_ref().map_or(0, Vec::len) {
                continue;
            }
            for (key, value) in [("Width", w.to_string()), ("Height", h.to_string()), ("Filter", "/DCTDecode".to_owned()), ("Length", jpeg.len().to_string())] {
                set(&mut object.value, key, value.as_bytes())?;
            }
            object.stream = Some(jpeg);
        }
        Ok(())
    }

    /// Draws `mark` on every page, over the page's content or (글 뒤로) showing only where the
    /// page is light. `boxes` gives each page's body area (left, top, right, bottom in 1/96
    /// inch) for 쪽 기준; without one the whole paper is used.
    pub(crate) fn stamp(&mut self, mark: &StampMark, boxes: &[[f32; 4]]) -> Result<(), String> {
        let drawing = self.add_mark(mark);
        let (alpha, behind) = match mark {
            StampMark::Text { alpha, behind, .. } | StampMark::Picture { alpha, behind, .. } => (*alpha, *behind),
        };
        let state = self.add_value(format!(
            "<< /Type /ExtGState /ca {alpha:.4} /CA {alpha:.4} /BM /{} >>", if behind { "Multiply" } else { "Normal" }
        ));
        let opening = self.add_stream("", b"q\n".to_vec());
        for (index, page) in self.pages()?.into_iter().enumerate() {
            let (width, height) = self.page_size(page)?;
            // The area in points, from the page's lower left.
            let area = boxes.get(index).map_or([0.0, 0.0, width, height], |sides| {
                let [left, top, right, bottom] = sides.map(|side| f64::from(side) * 0.75);
                [left, height - bottom, right, height - top]
            });
            let (across, down) = (area[2] - area[0], area[3] - area[1]);
            let mut content = b"\nQ\nq\n/JueonyMarkState gs\n".to_vec();
            match mark {
                StampMark::Text { angle, .. } => {
                    let (sin, cos) = f64::from(*angle).to_radians().sin_cos();
                    content.extend(format!(
                        "{cos:.6} {sin:.6} {:.6} {cos:.6} {:.2} {:.2} cm\n/JueonyMark Do\n", -sin, area[0] + across / 2.0, area[1] + down / 2.0
                    ).bytes());
                }
                StampMark::Picture { width, height, fill, scale, .. } => {
                    content.extend(format!("{:.2} {:.2} {across:.2} {down:.2} re W n\n", area[0], area[1]).bytes());
                    let (w, h) = (f64::from(*width) * 0.75 * scale, f64::from(*height) * 0.75 * scale);
                    for [x, y, w, h] in picture_places(*fill, across, down, w.max(1.0), h.max(1.0)) {
                        content.extend(format!("q {w:.2} 0 0 {h:.2} {:.2} {:.2} cm /JueonyMark Do Q\n", area[0] + x, area[1] + y).bytes());
                    }
                }
            }
            content.extend(b"Q\n");
            let closing = self.add_stream("", content);
            let object = self.objects.get_mut(&page).ok_or_else(damaged)?;
            let before = get(&object.value, "Contents").ok_or_else(damaged)?;
            let before = std::str::from_utf8(before).map_err(|_| damaged())?.trim().trim_matches(['[', ']']).to_owned();
            set(&mut object.value, "Contents", format!("[{opening} 0 R {before} {closing} 0 R]").as_bytes())?;
            let mut resources = get(&object.value, "Resources").ok_or_else(damaged)?.to_vec();
            for (kind, name, id) in [("XObject", "JueonyMark", drawing), ("ExtGState", "JueonyMarkState", state)] {
                let mut inner = get(&resources, kind).map_or_else(|| b"<< >>".to_vec(), <[u8]>::to_vec);
                set(&mut inner, name, format!("{id} 0 R").as_bytes())?;
                set(&mut resources, kind, &inner)?;
            }
            set(&mut object.value, "Resources", &resources)?;
        }
        Ok(())
    }

    /// The watermark's own drawing, shared by every page.
    fn add_mark(&mut self, mark: &StampMark) -> i32 {
        match mark {
            StampMark::Text { path, size, colour, .. } => {
                let ink = colour.map(|part| f64::from(part) / 255.0);
                let mut content = format!("{:.4} {:.4} {:.4} rg\n", ink[0], ink[1], ink[2]).into_bytes();
                content.extend(path.bytes());
                let (w, h) = (size.0 + 8.0, size.1 + 8.0);
                self.add_stream(&format!("/Type /XObject /Subtype /Form /BBox [{:.2} {:.2} {w:.2} {h:.2}] /Resources << >>", -w, -h), content)
            }
            StampMark::Picture { width, height, rgb, mask, .. } => {
                let shape = format!("/Type /XObject /Subtype /Image /Width {width} /Height {height} /BitsPerComponent 8 /Filter /FlateDecode");
                let mask = self.add_stream(&format!("{shape} /ColorSpace /DeviceGray"), miniz_oxide::deflate::compress_to_vec_zlib(mask, 6));
                self.add_stream(&format!("{shape} /ColorSpace /DeviceRGB /SMask {mask} 0 R"), miniz_oxide::deflate::compress_to_vec_zlib(rgb, 6))
            }
        }
    }
}

impl PdfObject {
    /// An image object's width, height, whether it is grey, and its blue, green, red, unused
    /// bytes; `None` for kinds that stay as they are.
    fn pixels(&self) -> Option<(u32, u32, bool, Vec<u8>)> {
        let data = self.stream.as_ref()?;
        let size = |key| get(&self.value, key).and_then(number).map(|value| value as u32);
        let (width, height) = (size("Width")?, size("Height")?);
        let count = width as usize * height as usize;
        let grey = is(&self.value, "ColorSpace", b"/DeviceGray");
        if is(&self.value, "Filter", b"/DCTDecode") {
            return crate::wic_encode::decode(data).filter(|(w, h, _)| (*w, *h) == (width, height)).map(|(w, h, pixels)| (w, h, grey, pixels));
        }
        if !is(&self.value, "Filter", b"/FlateDecode") || !is(&self.value, "BitsPerComponent", b"8") || get(&self.value, "DecodeParms").is_some() {
            return None;
        }
        let raw = miniz_oxide::inflate::decompress_to_vec_zlib(data).ok()?;
        if grey && raw.len() == count {
            return Some((width, height, true, raw.iter().flat_map(|value| [*value, *value, *value, 255]).collect()));
        }
        (is(&self.value, "ColorSpace", b"/DeviceRGB") && raw.len() == count * 3)
            .then(|| (width, height, false, raw.chunks_exact(3).flat_map(|pixel| [pixel[2], pixel[1], pixel[0], 255]).collect()))
    }
}

/// `pixels` with its longer side at most `limit`, averaging the pixels that fall together.
fn shrink(pixels: Vec<u8>, width: u32, height: u32, limit: u32) -> (Vec<u8>, u32, u32) {
    let longer = width.max(height);
    if limit == 0 || longer <= limit {
        return (pixels, width, height);
    }
    let scaled = |side: u32| ((u64::from(side) * u64::from(limit) / u64::from(longer)) as u32).max(1);
    let (w, h) = (scaled(width), scaled(height));
    let span = |at: u32, parts: u32, whole: u32| {
        let start = u64::from(at) * u64::from(whole) / u64::from(parts);
        let end = (u64::from(at + 1) * u64::from(whole)).div_ceil(u64::from(parts));
        start as usize..end as usize
    };
    let mut out = Vec::with_capacity(w as usize * h as usize * 4);
    for y in 0..h {
        let rows = span(y, h, height);
        for x in 0..w {
            let (mut sum, mut count) = ([0_u32; 3], 0);
            for row in rows.clone() {
                for column in span(x, w, width) {
                    let at = (row * width as usize + column) * 4;
                    for (total, value) in sum.iter_mut().zip(&pixels[at..at + 3]) {
                        *total += u32::from(*value);
                    }
                    count += 1;
                }
            }
            out.extend(sum.map(|total| (total / count.max(1)) as u8));
            out.push(255);
        }
    }
    (out, w, h)
}

/// Where a picture watermark goes in an area `across` by `down` points, from its lower left, by
/// `fill`, an index into `print_extras::PICTURE_FILLS`.
fn picture_places(fill: usize, across: f64, down: f64, w: f64, h: f64) -> Vec<[f64; 4]> {
    match fill {
        1 => vec![[0.0, 0.0, across, down]],
        2 => {
            // At most 60 tiles a side, so a tiny picture cannot grow the file without end.
            let (columns, rows) = (((across / w).ceil() as usize).clamp(1, 60), ((down / h).ceil() as usize).clamp(1, 60));
            (0..rows).flat_map(|row| (0..columns).map(move |column| [column as f64 * w, down - (row + 1) as f64 * h, w, h])).collect()
        }
        _ => {
            let (x, y) = crate::print_extras::picture_anchor(fill);
            vec![[(across - w) * x, (down - h) * (1.0 - y), w, h]]
        }
    }
}

/// A watermark ready to draw, made on a worker by `print_watermark::prepare`.
pub(crate) enum StampMark {
    Text {
        /// Path operators round the text's middle, in points, filled.
        path: String,
        /// The text's width and height in points.
        size: (f64, f64),
        colour: [u8; 3],
        /// Degrees, counter-clockwise.
        angle: i32,
        alpha: f64,
        behind: bool,
    },
    Picture { width: u32, height: u32, rgb: Vec<u8>, mask: Vec<u8>, fill: usize, scale: f64, alpha: f64, behind: bool },
}

#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct PdfBookmark {
    pub(crate) level: u8,
    pub(crate) title: String,
    /// Counted from 0 among the saved pages.
    pub(crate) page: usize,
    /// Points from the page's top.
    pub(crate) top: f64,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct PdfInformation {
    pub(crate) title: String,
    pub(crate) author: String,
    pub(crate) subject: String,
    pub(crate) keywords: String,
    /// Year, month, day, hour, minute, second, UTC.
    pub(crate) moment: [u16; 6],
}

impl PdfInformation {
    fn stamp(&self) -> String {
        let [year, month, day, hour, minute, second] = self.moment;
        format!("D:{year:04}{month:02}{day:02}{hour:02}{minute:02}{second:02}Z")
    }

    fn xmp(&self, archive: bool) -> String {
        let escape = |text: &str| -> String {
            text.chars().filter(|unit| !unit.is_control() || *unit == '\n').collect::<String>()
                .replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
        };
        let [year, month, day, hour, minute, second] = self.moment;
        let moment = format!("{year:04}-{month:02}-{day:02}T{hour:02}:{minute:02}:{second:02}Z");
        let mut body = String::new();
        if archive {
            body.push_str("<pdfaid:part>2</pdfaid:part><pdfaid:conformance>B</pdfaid:conformance>");
        }
        let alternative = |name: &str, text: &str| format!("<dc:{name}><rdf:Alt><rdf:li xml:lang=\"x-default\">{}</rdf:li></rdf:Alt></dc:{name}>", escape(text));
        if !self.title.trim().is_empty() {
            body.push_str(&alternative("title", &self.title));
        }
        if !self.author.trim().is_empty() {
            body.push_str(&format!("<dc:creator><rdf:Seq><rdf:li>{}</rdf:li></rdf:Seq></dc:creator>", escape(&self.author)));
        }
        if !self.subject.trim().is_empty() {
            body.push_str(&alternative("description", &self.subject));
        }
        if !self.keywords.trim().is_empty() {
            body.push_str(&format!("<pdf:Keywords>{}</pdf:Keywords>", escape(&self.keywords)));
        }
        format!(
            "<?xpacket begin=\"\u{FEFF}\" id=\"W5M0MpCehiHzreSzNTczkc9d\"?>\n<x:xmpmeta xmlns:x=\"adobe:ns:meta/\">\
             <rdf:RDF xmlns:rdf=\"http://www.w3.org/1999/02/22-rdf-syntax-ns#\"><rdf:Description rdf:about=\"\" \
             xmlns:dc=\"http://purl.org/dc/elements/1.1/\" xmlns:xmp=\"http://ns.adobe.com/xap/1.0/\" \
             xmlns:pdf=\"http://ns.adobe.com/pdf/1.3/\" xmlns:pdfaid=\"http://www.aiim.org/pdfa/ns/id/\">{body}\
             <pdf:Producer>Jueony</pdf:Producer><xmp:CreatorTool>Jueony</xmp:CreatorTool>\
             <xmp:CreateDate>{moment}</xmp:CreateDate><xmp:ModifyDate>{moment}</xmp:ModifyDate>\
             </rdf:Description></rdf:RDF></x:xmpmeta>\n<?xpacket end=\"w\"?>"
        )
    }
}

/// A small ICC version 2 display profile with sRGB's primaries and tone curve.
fn srgb_profile() -> Vec<u8> {
    let fixed = |value: f64| ((value * 65536.0).round() as i32).to_be_bytes();
    let xyz = |x: f64, y: f64, z: f64| {
        let mut tag = b"XYZ \0\0\0\0".to_vec();
        for part in [x, y, z] {
            tag.extend(fixed(part));
        }
        tag
    };
    let mut curve = b"curv\0\0\0\0".to_vec();
    curve.extend(1024_u32.to_be_bytes());
    for step in 0..1024 {
        let value = f64::from(step) / 1023.0;
        let linear = if value <= 0.04045 { value / 12.92 } else { ((value + 0.055) / 1.055).powf(2.4) };
        curve.extend(((linear * 65535.0).round() as u16).to_be_bytes());
    }
    let name = b"sRGB display\0";
    let mut description = b"desc\0\0\0\0".to_vec();
    description.extend((name.len() as u32).to_be_bytes());
    description.extend(name);
    description.extend([0_u8; 78]);
    let rights = b"text\0\0\0\0No rights reserved\0".to_vec();
    // Primaries adapted to the D50 white every profile is written against.
    let tags: [(&[u8; 4], Vec<u8>); 9] = [
        (b"desc", description), (b"cprt", rights), (b"wtpt", xyz(0.9642, 1.0, 0.8249)),
        (b"rXYZ", xyz(0.43607, 0.22249, 0.01392)), (b"gXYZ", xyz(0.38515, 0.71687, 0.09708)), (b"bXYZ", xyz(0.14307, 0.06061, 0.71410)),
        (b"rTRC", curve.clone()), (b"gTRC", curve.clone()), (b"bTRC", curve),
    ];
    let mut table = (tags.len() as u32).to_be_bytes().to_vec();
    let mut data: Vec<u8> = Vec::new();
    let start = 128 + 4 + tags.len() * 12;
    for (signature, tag) in &tags {
        table.extend(*signature);
        table.extend(((start + data.len()) as u32).to_be_bytes());
        table.extend((tag.len() as u32).to_be_bytes());
        data.extend(tag);
        while data.len() % 4 != 0 {
            data.push(0);
        }
    }
    let mut out = vec![0_u8; 128];
    out[..4].copy_from_slice(&((start + data.len()) as u32).to_be_bytes());
    out[8..12].copy_from_slice(&[2, 0x10, 0, 0]);
    out[12..24].copy_from_slice(b"mntrRGB XYZ ");
    for (at, value) in [2026_u16, 1, 1, 0, 0, 0].into_iter().enumerate() {
        out[24 + at * 2..26 + at * 2].copy_from_slice(&value.to_be_bytes());
    }
    out[36..40].copy_from_slice(b"acsp");
    for (at, part) in [0.9642, 1.0, 0.8249].into_iter().enumerate() {
        out[68 + at * 4..72 + at * 4].copy_from_slice(&fixed(part));
    }
    out.extend(table);
    out.extend(data);
    out
}
