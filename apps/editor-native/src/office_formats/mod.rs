//! Documents in other programs' formats: written for 다른 이름으로 저장하기 and 블록 저장, and read for
//! 불러오기, PDF를 오피스 문서로 변환하기 and 그림을 오피스 문서로 변환하기. Every format goes through one
//! [`flow::Flow`], which is read from and written as HWPX.
use std::path::Path;

mod codepage;
mod doc_parts;
mod doc_read;
mod docx_read;
mod docx_write;
pub mod flow;
mod hml;
mod html_read;
mod html_write;
mod hwp3_write;
mod hwpx_read;
mod hwpx_write;
mod images;
mod odt_read;
mod odt_write;
mod package;
mod pdf_flow;
mod pdf_parse;
mod pdf_unlock;
mod rtf_read;
mod rtf_write;

use flow::{Block, Flow};
pub use pdf_flow::{NEEDS_OWNER, NEEDS_PASSWORD};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum OfficeFormat {
    Html,
    Rtf,
    /// Rich text under Word 97's extension; the window says so before it is written.
    Doc,
    Docx,
    Odt,
    Hml,
    /// Hangul 3.0~97, whose files are .hwp too.
    Hwp97,
    /// The text alone, as UTF-8 with a byte order mark.
    Text,
}

impl OfficeFormat {
    /// The format an extension names. Hangul 97's is the same as HWP's, so it is never one.
    pub fn of(path: &Path) -> Option<Self> {
        Some(match path.extension()?.to_str()?.to_ascii_lowercase().as_str() {
            "htm" | "html" => Self::Html,
            "rtf" => Self::Rtf,
            "doc" => Self::Doc,
            "docx" => Self::Docx,
            "odt" => Self::Odt,
            "hml" => Self::Hml,
            "txt" => Self::Text,
            _ => return None,
        })
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Html => "서식 있는 인터넷 문서",
            Self::Rtf => "서식 있는 문자열(RTF)",
            Self::Doc => "Word 97-2003 문서",
            Self::Docx => "Word 문서",
            Self::Odt => "개방형 문서(ODT)",
            Self::Hml => "HWPML 문서",
            Self::Hwp97 => "한글 97 문서",
            Self::Text => "텍스트 문서",
        }
    }
}

/// A finished file and what it could not hold, in the words shown to the user.
pub struct Converted {
    pub bytes: Vec<u8>,
    pub losses: Vec<&'static str>,
}

/// A web page with its pictures as files of their own.
pub struct WebPage {
    pub html: Vec<u8>,
    /// Each picture's file name and bytes, for the folder the page names.
    pub pictures: Vec<(String, Vec<u8>)>,
    pub losses: Vec<&'static str>,
}

const NOT_READ: &str = "문서를 읽을 수 없습니다. 파일이 손상되었거나 지원하지 않는 형식입니다.";
const NOT_WRITTEN: &str = "문서를 이 형식으로 만들 수 없습니다.";
const PICTURED: &str = "그리기 개체·글맵시·차트·OLE·양식 개체(그림으로 들어가 고칠 수 없습니다)";
const LOST_MEMOS: &str = "메모";

/// The document in `hwpx` in another format. `title` names it when it has no title of its own.
pub fn export(hwpx: &[u8], title: &str, format: OfficeFormat) -> Result<Converted, &'static str> {
    // Other programs have no objects like Hangul's, so each goes out as a picture of itself.
    let pictured = if format == OfficeFormat::Text { None } else { crate::adapters::engine_calls::objects_as_pictures(hwpx) };
    let mut flow = hwpx_read::read(pictured.as_ref().map_or(hwpx, |(copy, _)| copy)).ok_or(NOT_WRITTEN)?;
    if flow.title.is_empty() {
        title.clone_into(&mut flow.title);
    }
    flow.settle_memos();
    let mut losses = flow.losses.clone();
    if pictured.is_some() {
        losses.insert(PICTURED);
    }
    if matches!(format, OfficeFormat::Hml | OfficeFormat::Hwp97) && flow.has_memos() {
        losses.insert(LOST_MEMOS);
    }
    let bytes = match format {
        OfficeFormat::Html => html_write::write(&flow).into_bytes(),
        OfficeFormat::Rtf | OfficeFormat::Doc => rtf_write::write(&flow),
        OfficeFormat::Docx => docx_write::write(&flow).ok_or(NOT_WRITTEN)?,
        OfficeFormat::Odt => odt_write::write(&flow).ok_or(NOT_WRITTEN)?,
        OfficeFormat::Hml => hml::write(&flow),
        OfficeFormat::Hwp97 => {
            let (bytes, more) = hwp3_write::write(&flow);
            losses.extend(more);
            bytes
        }
        OfficeFormat::Text => {
            losses.clear();
            let mut text = String::from("\u{FEFF}");
            for section in &flow.sections {
                plain_text(&section.blocks, &mut text);
            }
            text.into_bytes()
        }
    };
    Ok(Converted { bytes, losses: losses.into_iter().collect() })
}

/// The document in `hwpx` as a web page whose pictures lie in `folder` beside it.
pub fn web_page(hwpx: &[u8], title: &str, folder: &str) -> Result<WebPage, &'static str> {
    let mut flow = hwpx_read::read(hwpx).ok_or(NOT_WRITTEN)?;
    if flow.title.is_empty() {
        title.clone_into(&mut flow.title);
    }
    let losses = flow.losses.iter().copied().collect();
    let (html, pictures) = html_write::write_beside(&flow, folder);
    Ok(WebPage { html: html.into_bytes(), pictures, losses })
}

fn plain_text(blocks: &[Block], text: &mut String) {
    for block in blocks {
        match block {
            Block::Paragraph(paragraph) => {
                if let Some(mark) = &paragraph.list {
                    text.push_str(&mark.marker);
                    text.push(' ');
                }
                text.push_str(&paragraph.text().replace('\n', "\r\n"));
                text.push_str("\r\n");
            }
            Block::Table(table) => {
                for row in 0..table.rows {
                    let cells: Vec<String> = table.row_cells(row).into_iter().map(|cell| {
                        let mut inside = String::new();
                        plain_text(&cell.blocks, &mut inside);
                        inside.trim_end().replace("\r\n", " ")
                    }).collect();
                    text.push_str(&cells.join("\t"));
                    text.push_str("\r\n");
                }
            }
        }
    }
}

/// Whether `bytes` start a Hangul 3.0~97 document, which the engine reads by itself.
pub fn is_hwp97(bytes: &[u8]) -> bool {
    bytes.starts_with(b"HWP Document File V3.")
}

/// A document of another program as HWPX. `path` tells its kind and where its pictures may lie.
pub fn import(bytes: &[u8], path: &Path) -> Result<Converted, &'static str> {
    let mut flow = if rtf_read::is_rtf(bytes) {
        rtf_read::read(bytes)
    } else if hml::is_hml(bytes) {
        hml::read(bytes)
    } else if bytes.starts_with(b"PK") {
        // A package says what it is, whatever its name says.
        docx_read::read(bytes).or_else(|| odt_read::read(bytes))
    } else if bytes.starts_with(&[0xD0, 0xCF, 0x11, 0xE0]) {
        Some(doc_read::read(bytes)?)
    } else if OfficeFormat::of(path) == Some(OfficeFormat::Html) {
        Some(html_read::read(bytes, path.parent()))
    } else {
        None
    }.ok_or(NOT_READ)?;
    if flow.title.is_empty() {
        flow.title = path.file_stem().map(|stem| stem.to_string_lossy().into_owned()).unwrap_or_default();
    }
    flow.settle_memos();
    let losses = flow.losses.iter().copied().collect();
    Ok(Converted { bytes: hwpx_write::write(&flow).ok_or(NOT_READ)?, losses })
}

/// PDF를 오피스 문서로 변환하기: every page as HWPX, or as a Word document. `password` opens a locked
/// one; it fails with [`NEEDS_PASSWORD`] or [`NEEDS_OWNER`] when another is needed.
pub fn convert_pdf(bytes: &[u8], title: &str, word: bool, password: &str) -> Result<Converted, &'static str> {
    finish(pdf_flow::read_pdf(bytes, password)?, title, word)
}

/// 그림을 오피스 문서로 변환하기: the pictures' text and the pictures, as HWPX or as a Word document.
pub fn convert_pictures(pictures: &[Vec<u8>], title: &str, word: bool) -> Result<Converted, &'static str> {
    finish(pdf_flow::read_pictures(pictures)?, title, word)
}

fn finish(mut flow: Flow, title: &str, word: bool) -> Result<Converted, &'static str> {
    title.clone_into(&mut flow.title);
    let losses = flow.losses.iter().copied().collect();
    let bytes = if word { docx_write::write(&flow) } else { hwpx_write::write(&flow) }.ok_or(NOT_WRITTEN)?;
    Ok(Converted { bytes, losses })
}
