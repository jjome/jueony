//! 문서 정보 › 글꼴 정보, 그림 정보 and 사용자 지정, and 저장 설정's HWP compression.
//!
//! 사용자 지정 properties are name and text pairs. HWPX keeps each as an `opf:meta` of
//! `content.hpf` named `jueony:custom:<이름>`, and HWP keeps them all in one stream of its own,
//! `/JueonyCustomProperties`, as UTF-8 JSON. Both are written together so either format saves them.

use std::collections::{BTreeMap, BTreeSet};

use super::EngineDocument;
use ::rhwp::model::control::Control;
use ::rhwp::model::document::Document;
use ::rhwp::model::paragraph::Paragraph;
use ::rhwp::model::shape::{Caption, ShapeObject};
use crate::{AppliedEdit, BodyParagraph, EditDocumentError};

const STREAM: &str = "/JueonyCustomProperties";
const PACKAGE: &str = "Contents/content.hpf";
pub(super) const META_PREFIX: &str = "jueony:custom:";
const COUNT_LIMIT: usize = 64;
const NAME_LIMIT: usize = 128;
const VALUE_LIMIT: usize = 2048;

/// One font the document names.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DocumentFont {
    pub name: String,
    /// The font the file itself names to stand in for it.
    pub substitute: Option<String>,
    /// Whether some text in the document is set in it.
    pub used: bool,
    /// Whether the file carries the font.
    pub embedded: bool,
}

/// One picture the document holds or links to.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DocumentPictureFile {
    /// The stored name ("image1.png") or the linked file's path.
    pub name: String,
    /// The format in capitals ("PNG").
    pub format: String,
    pub bytes: u64,
    /// The picture's own size in pixels; zero where its header does not say.
    pub pixels: (u32, u32),
    pub linked: bool,
    /// How many picture objects show it.
    pub uses: u32,
    /// The size of the first of them, in HWPUNIT.
    pub shown: (u32, u32),
}

/// Calls `visit` on every paragraph of the document: body, tables, captions, boxes, headers,
/// notes and master pages.
fn walk(document: &Document, visit: &mut dyn FnMut(&Paragraph), picture: &mut dyn FnMut(u16, u32, u32)) {
    for section in &document.sections {
        for page in &section.section_def.master_pages {
            paragraphs(&page.paragraphs, visit, picture);
        }
        paragraphs(&section.paragraphs, visit, picture);
    }
}

fn paragraphs(list: &[Paragraph], visit: &mut dyn FnMut(&Paragraph), picture: &mut dyn FnMut(u16, u32, u32)) {
    for paragraph in list {
        visit(paragraph);
        for control in &paragraph.controls {
            match control {
                Control::Table(table) => {
                    for cell in &table.cells {
                        paragraphs(&cell.paragraphs, visit, picture);
                    }
                    caption(table.caption.as_ref(), visit, picture);
                }
                Control::Shape(object) => shape(object, visit, picture),
                Control::Picture(object) => {
                    picture(object.image_attr.bin_data_id, object.common.width as u32, object.common.height as u32);
                    caption(object.caption.as_ref(), visit, picture);
                }
                Control::Header(story) => paragraphs(&story.paragraphs, visit, picture),
                Control::Footer(story) => paragraphs(&story.paragraphs, visit, picture),
                Control::Footnote(story) => paragraphs(&story.paragraphs, visit, picture),
                Control::Endnote(story) => paragraphs(&story.paragraphs, visit, picture),
                Control::HiddenComment(story) => paragraphs(&story.paragraphs, visit, picture),
                _ => {}
            }
        }
    }
}

fn caption(story: Option<&Caption>, visit: &mut dyn FnMut(&Paragraph), picture: &mut dyn FnMut(u16, u32, u32)) {
    if let Some(story) = story {
        paragraphs(&story.paragraphs, visit, picture);
    }
}

fn shape(object: &ShapeObject, visit: &mut dyn FnMut(&Paragraph), picture: &mut dyn FnMut(u16, u32, u32)) {
    match object {
        ShapeObject::Group(group) => {
            for child in &group.children {
                shape(child, visit, picture);
            }
            caption(group.caption.as_ref(), visit, picture);
        }
        ShapeObject::Picture(object) => {
            picture(object.image_attr.bin_data_id, object.common.width as u32, object.common.height as u32);
            caption(object.caption.as_ref(), visit, picture);
        }
        ShapeObject::Chart(chart) => caption(chart.caption.as_ref(), visit, picture),
        ShapeObject::Ole(ole) => caption(ole.caption.as_ref(), visit, picture),
        _ => {}
    }
    if let Some(drawing) = object.drawing() {
        if let Some(text_box) = &drawing.text_box {
            paragraphs(&text_box.paragraphs, visit, picture);
        }
        caption(drawing.caption.as_ref(), visit, picture);
    }
}

/// Which of the seven font languages draws `unit`, as Hangul sorts characters.
fn language(unit: char) -> usize {
    match unit as u32 {
        0x1100..=0x11FF | 0x3130..=0x318F | 0xA960..=0xA97F | 0xAC00..=0xD7FF => 0,
        0x0020..=0x024F => 1,
        0x2E80..=0x2FDF | 0x3400..=0x4DBF | 0x4E00..=0x9FFF | 0xF900..=0xFAFF | 0x20000..=0x2FA1F => 2,
        0x3040..=0x30FF | 0x31F0..=0x31FF => 3,
        0x2000..=0x2BFF | 0x3000..=0x303F | 0xFF00..=0xFFEF => 5,
        0xE000..=0xF8FF => 6,
        _ => 4,
    }
}

/// The pixel size a picture file's header states.
fn pixel_size(bytes: &[u8]) -> (u32, u32) {
    let be32 = |at: usize| bytes.get(at..at + 4).map(|part| u32::from_be_bytes([part[0], part[1], part[2], part[3]]));
    let le32 = |at: usize| bytes.get(at..at + 4).map(|part| i32::from_le_bytes([part[0], part[1], part[2], part[3]]));
    let le16 = |at: usize| bytes.get(at..at + 2).map(|part| u32::from(u16::from_le_bytes([part[0], part[1]])));
    if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
        return (be32(16).unwrap_or(0), be32(20).unwrap_or(0));
    }
    if bytes.starts_with(b"GIF8") {
        return (le16(6).unwrap_or(0), le16(8).unwrap_or(0));
    }
    if bytes.starts_with(b"BM") {
        return (le32(18).unwrap_or(0).unsigned_abs(), le32(22).unwrap_or(0).unsigned_abs());
    }
    if bytes.starts_with(&[0xFF, 0xD8]) {
        let mut at = 2;
        while let Some(&[0xFF, marker]) = bytes.get(at..at + 2).and_then(|part| <&[u8; 2]>::try_from(part).ok()) {
            if marker == 0xFF {
                at += 1;
                continue;
            }
            let Some(length) = bytes.get(at + 2..at + 4).map(|part| usize::from(u16::from_be_bytes([part[0], part[1]]))) else { break };
            if matches!(marker, 0xC0..=0xCF) && !matches!(marker, 0xC4 | 0xC8 | 0xCC) {
                return bytes.get(at + 5..at + 9).map_or((0, 0), |part| {
                    (u32::from(u16::from_be_bytes([part[2], part[3]])), u32::from(u16::from_be_bytes([part[0], part[1]])))
                });
            }
            at += 2 + length.max(2);
        }
    }
    (0, 0)
}

fn unescape(text: &str) -> String {
    text.replace("&lt;", "<").replace("&gt;", ">").replace("&quot;", "\"").replace("&apos;", "'")
        .replace("&#13;", "\r").replace("&#xD;", "\r").replace("&#10;", "\n").replace("&#xA;", "\n").replace("&amp;", "&")
}

fn escape(text: &str) -> String {
    text.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;").replace('\r', "&#13;")
}

/// Jueony's `meta` elements in `content.hpf`: where each stands, its name and its value.
fn metas(xml: &str) -> Vec<(std::ops::Range<usize>, String, String)> {
    let mut found = Vec::new();
    let mut from = 0;
    while let Some(at) = xml[from..].find(META_PREFIX).map(|at| from + at) {
        from = at + META_PREFIX.len();
        let Some(start) = xml[..at].rfind('<') else { continue };
        let Some(quote) = xml[..at].chars().next_back().filter(|unit| matches!(unit, '"' | '\'')) else { continue };
        let Some(name_end) = xml[from..].find(quote).map(|end| from + end) else { continue };
        let Some(open_end) = xml[name_end..].find('>').map(|end| name_end + end) else { continue };
        let name = unescape(&xml[from..name_end]);
        let tag: String = xml[start + 1..].chars().take_while(|unit| !unit.is_whitespace() && *unit != '>' && *unit != '/').collect();
        if xml[..open_end].ends_with('/') {
            found.push((start..open_end + 1, name, String::new()));
            from = open_end + 1;
            continue;
        }
        let close = format!("</{tag}>");
        let Some(end) = xml[open_end..].find(&close).map(|end| open_end + end) else { continue };
        found.push((start..end + close.len(), name, unescape(&xml[open_end + 1..end])));
        from = end + close.len();
    }
    found
}

/// `xml` with Jueony's `meta` elements replaced by `properties`; `None` without a metadata element.
fn with_metas(xml: &str, properties: &[(String, String)]) -> Option<String> {
    let mut out = xml.to_owned();
    for (range, _, _) in metas(xml).into_iter().rev() {
        out.replace_range(range, "");
    }
    let close = out.rfind("metadata>")?;
    let start = out[..close].rfind("</")?;
    let prefix = out[start + 2..close].to_owned();
    if !prefix.is_empty() && !prefix.ends_with(':') {
        return None;
    }
    let added: String = properties.iter().map(|(name, value)| {
        format!("<{prefix}meta name=\"{META_PREFIX}{}\" content=\"text\">{}</{prefix}meta>", escape(name), escape(value))
    }).collect();
    out.insert_str(start, &added);
    Some(out)
}

fn stream_properties(document: &Document) -> Option<Vec<(String, String)>> {
    let (_, bytes) = document.extra_streams.iter().find(|(path, _)| path.trim_start_matches('/') == &STREAM[1..])?;
    serde_json::from_slice(bytes).ok()
}

fn package_properties(document: &Document) -> Vec<(String, String)> {
    document.hwpx_aux_entries.iter().find(|(path, _)| path == PACKAGE)
        .and_then(|(_, bytes)| std::str::from_utf8(bytes).ok())
        .map(|xml| metas(xml).into_iter().map(|(_, name, value)| (name, value)).collect())
        .unwrap_or_default()
}

fn store_stream(document: &mut Document, properties: &[(String, String)]) -> Result<(), EditDocumentError> {
    document.extra_streams.retain(|(path, _)| path.trim_start_matches('/') != &STREAM[1..]);
    if !properties.is_empty() {
        let bytes = serde_json::to_vec(properties).map_err(|_| EditDocumentError::UnsupportedContent)?;
        document.extra_streams.push((STREAM.to_owned(), bytes));
    }
    Ok(())
}

impl EngineDocument {
    /// Every font the document names, the ones its text uses first.
    pub(crate) fn document_fonts(&self) -> Vec<DocumentFont> {
        let document = self.core.document();
        let info = &document.doc_info;
        let mut used: BTreeSet<(usize, u16)> = BTreeSet::new();
        walk(document, &mut |paragraph| {
            let mut position = 0_u32;
            let mut run = 0;
            for (index, unit) in paragraph.text.chars().enumerate() {
                // Controls take places of their own between characters.
                position = paragraph.char_offsets.get(index).copied().unwrap_or(position);
                while paragraph.char_shapes.get(run + 1).is_some_and(|next| next.start_pos <= position) {
                    run += 1;
                }
                position += unit.len_utf16() as u32;
                if unit.is_control() || unit == '\u{FFFC}' {
                    continue;
                }
                let Some(shape) = paragraph.char_shapes.get(run).and_then(|at| info.char_shapes.get(at.char_shape_id as usize)) else { continue };
                let language = language(unit);
                used.insert((language, shape.font_ids[language]));
            }
        }, &mut |_, _, _| {});
        let mut fonts: Vec<DocumentFont> = Vec::new();
        for (language, faces) in info.font_faces.iter().enumerate() {
            for (index, face) in faces.iter().enumerate() {
                let shown = used.contains(&(language, index as u16));
                match fonts.iter_mut().find(|font| font.name == face.name) {
                    Some(font) => font.used |= shown,
                    None => fonts.push(DocumentFont {
                        name: face.name.clone(),
                        substitute: face.subst_font.as_ref().map(|font| font.face.clone()).or_else(|| face.alt_name.clone())
                            .filter(|name| !name.trim().is_empty()),
                        used: shown,
                        embedded: face.is_embedded,
                    }),
                }
            }
        }
        fonts.sort_by(|a, b| b.used.cmp(&a.used).then_with(|| a.name.cmp(&b.name)));
        fonts
    }

    /// Every picture file the document holds or links to, in storage order.
    pub(crate) fn document_picture_files(&self) -> Vec<DocumentPictureFile> {
        let document = self.core.document();
        let mut uses: BTreeMap<u16, (u32, u32, u32)> = BTreeMap::new();
        walk(document, &mut |_| {}, &mut |id, width, height| {
            uses.entry(id).or_insert((0, width, height)).0 += 1;
        });
        document.doc_info.bin_data_list.iter().enumerate().filter_map(|(index, record)| {
            // A picture names its file by its place in the list, counted from 1.
            let (count, width, height) = uses.get(&(index as u16 + 1)).copied().unwrap_or((0, 0, 0));
            let linked = record.abs_path.as_deref().or(record.rel_path.as_deref()).filter(|path| !path.is_empty());
            if let Some(path) = linked {
                let format = path.rsplit_once('.').map_or("", |(_, extension)| extension);
                return Some(DocumentPictureFile {
                    name: path.to_owned(), format: format.to_uppercase(), linked: true, uses: count, shown: (width, height),
                    ..Default::default()
                });
            }
            let content = document.bin_data_content.iter().find(|content| content.id == record.storage_id)?;
            let extension = content.extension.trim_start_matches('.').to_lowercase();
            const PICTURES: [&str; 14] =
                ["png", "jpg", "jpeg", "gif", "bmp", "dib", "tif", "tiff", "wmf", "emf", "svg", "webp", "pcx", "wdp"];
            if count == 0 && !PICTURES.contains(&extension.as_str()) {
                return None;
            }
            let pixels = content.data.load_limited_shared(64 << 20).map_or((0, 0), |bytes| pixel_size(&bytes));
            Some(DocumentPictureFile {
                name: format!("image{}.{extension}", record.storage_id),
                format: extension.to_uppercase(),
                bytes: content.data.len() as u64,
                pixels, linked: false, uses: count, shown: (width, height),
            })
        }).collect()
    }

    /// 사용자 지정: the document's own name and value pairs.
    pub(crate) fn custom_properties(&self) -> Vec<(String, String)> {
        let document = self.core.document();
        stream_properties(document).unwrap_or_else(|| package_properties(document))
    }

    /// Replaces the 사용자 지정 pairs as one undo step.
    pub(crate) fn set_custom_properties(&mut self, properties: &[(String, String)]) -> Result<AppliedEdit, EditDocumentError> {
        let first = BodyParagraph { section: 0, paragraph: 0 };
        let mut names = BTreeSet::new();
        let valid = |text: &str, limit: usize| {
            text.encode_utf16().count() <= limit && !text.chars().any(|unit| unit.is_control() && !matches!(unit, '\t' | '\r' | '\n'))
        };
        if properties.len() > COUNT_LIMIT || properties.iter().any(|(name, value)| {
            name.trim().is_empty() || !valid(name, NAME_LIMIT) || name.contains(['\r', '\n', '\t']) || !valid(value, VALUE_LIMIT)
                || !names.insert(name.clone())
        }) {
            return Err(EditDocumentError::InvalidRange);
        }
        if self.custom_properties() == properties {
            return Ok(AppliedEdit { changed: false, affected_from: first, insertion_end: None });
        }
        let summary = self.document_summary().filter(|summary| summary.editable).ok_or(EditDocumentError::UnsupportedContent)?;
        let has_package = self.core.document().hwpx_aux_entries.iter().any(|(path, _)| path == PACKAGE);
        self.atomic_edit(|core| {
            if !has_package {
                // The engine writes a whole `content.hpf` whenever the summary changes; change it and back.
                for suffix in [" ", ""] {
                    let state: serde_json::Value = serde_json::from_str(&core.get_document_metadata_native())
                        .map_err(|_| EditDocumentError::UnsupportedContent)?;
                    let fingerprint = state["fingerprint"].as_str().ok_or(EditDocumentError::UnsupportedContent)?.to_owned();
                    let [title, subject, author, keywords, description, date] = &summary.values;
                    let request = serde_json::json!({
                        "title": title, "subject": subject, "author": author, "keywords": keywords,
                        "description": format!("{description}{suffix}"), "date": date,
                    }).to_string();
                    core.set_document_metadata_native(&fingerprint, &request).map_err(|_| EditDocumentError::UnsupportedContent)?;
                }
            }
            let document = core.document_mut();
            store_stream(document, properties)?;
            let entry = document.hwpx_aux_entries.iter_mut().find(|(path, _)| path == PACKAGE).ok_or(EditDocumentError::UnsupportedContent)?;
            let xml = std::str::from_utf8(&entry.1).map_err(|_| EditDocumentError::UnsupportedContent)?;
            entry.1 = with_metas(xml, properties).ok_or(EditDocumentError::UnsupportedContent)?.into_bytes();
            Ok(())
        })?;
        Ok(AppliedEdit { changed: true, affected_from: first, insertion_end: None })
    }

    /// Before a save: a document read from HWPX takes its 사용자 지정 pairs along into HWP.
    /// Not an edit.
    pub(crate) fn carry_custom_properties(&mut self) {
        if stream_properties(self.core.document()).is_some() {
            return;
        }
        let properties = package_properties(self.core.document());
        if !properties.is_empty() {
            let _ = store_stream(self.core.document_mut(), &properties);
        }
    }

    /// 한글 문서(*.hwp) 압축 저장: whether the next HWP save deflates its streams. Not an edit.
    /// A protected or distribution document keeps what it has. True when it changed.
    pub(crate) fn set_hwp_compression(&mut self, compressed: bool) -> bool {
        let header = &mut self.core.document_mut().header;
        if header.compressed == compressed || header.encrypted || header.distribution {
            return false;
        }
        header.compressed = compressed;
        header.flags = if compressed { header.flags | 1 } else { header.flags & !1 };
        if let Some(byte) = header.raw_data.as_mut().and_then(|raw| raw.get_mut(36)) {
            *byte = if compressed { *byte | 1 } else { *byte & !1 };
        }
        true
    }
}
