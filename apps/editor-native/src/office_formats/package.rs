//! Reading and writing the ZIP packages HWPX, DOCX and ODT files are.
use std::io::{Cursor, Read, Write};

use roxmltree::{Document, Node, ParsingOptions};
use zip::{CompressionMethod, ZipArchive, ZipWriter, write::SimpleFileOptions};

const MAX_ENTRY: u64 = 256 * 1024 * 1024;
const MAX_TOTAL: u64 = 1024 * 1024 * 1024;

pub struct Package {
    archive: ZipArchive<Cursor<Vec<u8>>>,
    read: u64,
}

impl Package {
    pub fn open(bytes: &[u8]) -> Option<Self> {
        ZipArchive::new(Cursor::new(bytes.to_vec())).ok().map(|archive| Self { archive, read: 0 })
    }

    pub fn read(&mut self, path: &str) -> Option<Vec<u8>> {
        let entry = self.archive.by_name(path.trim_start_matches('/')).ok()?;
        if entry.size() > MAX_ENTRY || self.read + entry.size() > MAX_TOTAL {
            return None;
        }
        let mut bytes = Vec::new();
        entry.take(MAX_ENTRY).read_to_end(&mut bytes).ok()?;
        self.read += bytes.len() as u64;
        Some(bytes)
    }

    pub fn text(&mut self, path: &str) -> Option<String> {
        let bytes = self.read(path)?;
        match bytes.as_slice() {
            [0xFF, 0xFE, ..] | [0xFE, 0xFF, ..] => super::codepage::decode_unicode(&bytes),
            [0xEF, 0xBB, 0xBF, rest @ ..] => String::from_utf8(rest.to_vec()).ok(),
            _ => String::from_utf8(bytes).ok(),
        }
    }

    pub fn names(&self) -> Vec<String> {
        self.archive.file_names().map(str::to_owned).collect()
    }
}

pub struct PackageWriter {
    zip: ZipWriter<Cursor<Vec<u8>>>,
    failed: bool,
}

impl PackageWriter {
    /// Starts with `mimetype`, stored as it is, when the format wants that entry first.
    pub fn new(mimetype: Option<&str>) -> Self {
        let mut writer = Self { zip: ZipWriter::new(Cursor::new(Vec::new())), failed: false };
        if let Some(kind) = mimetype {
            writer.entry("mimetype", kind.as_bytes(), CompressionMethod::Stored);
        }
        writer
    }

    fn entry(&mut self, path: &str, bytes: &[u8], method: CompressionMethod) {
        let options = SimpleFileOptions::default().compression_method(method);
        self.failed |= self.zip.start_file(path, options).is_err() || self.zip.write_all(bytes).is_err();
    }

    pub fn add(&mut self, path: &str, bytes: &[u8]) {
        self.entry(path, bytes, CompressionMethod::Deflated);
    }

    /// Adds a picture: already compressed kinds are stored as they are.
    pub fn add_picture(&mut self, path: &str, bytes: &[u8]) {
        let packed = matches!(super::flow::image_extension(bytes), Some("png" | "jpg" | "gif"));
        self.entry(path, bytes, if packed { CompressionMethod::Stored } else { CompressionMethod::Deflated });
    }

    pub fn finish(self) -> Option<Vec<u8>> {
        if self.failed {
            return None;
        }
        self.zip.finish().ok().map(Cursor::into_inner)
    }
}

pub fn parse_xml(text: &str) -> Option<Document<'_>> {
    let options = ParsingOptions { allow_dtd: false, nodes_limit: u32::MAX, ..ParsingOptions::default() };
    Document::parse_with_options(text, options).ok()
}

/// XML nodes by local name, whatever prefix the file uses.
pub trait XmlNode<'a, 'input: 'a>: Sized {
    fn called(&self, name: &str) -> bool;
    fn child(&self, name: &str) -> Option<Node<'a, 'input>>;
    fn each(&self, name: &str) -> Vec<Node<'a, 'input>>;
    fn find(&self, name: &str) -> Option<Node<'a, 'input>>;
    /// The attribute `name` in any namespace.
    fn attr(&self, name: &str) -> Option<&'a str>;
    fn number(&self, name: &str) -> Option<i32>;
}

impl<'a, 'input: 'a> XmlNode<'a, 'input> for Node<'a, 'input> {
    fn called(&self, name: &str) -> bool {
        self.is_element() && self.tag_name().name() == name
    }

    fn child(&self, name: &str) -> Option<Node<'a, 'input>> {
        self.children().find(|node| node.called(name))
    }

    fn each(&self, name: &str) -> Vec<Node<'a, 'input>> {
        self.children().filter(|node| node.called(name)).collect()
    }

    fn find(&self, name: &str) -> Option<Node<'a, 'input>> {
        self.descendants().find(|node| node.called(name))
    }

    fn attr(&self, name: &str) -> Option<&'a str> {
        self.attributes().find(|attribute| attribute.name() == name).map(|attribute| attribute.value())
    }

    fn number(&self, name: &str) -> Option<i32> {
        let text = self.attr(name)?.trim();
        text.parse::<i32>().ok()
            // HWPX writes a negative offset as an unsigned number now and then.
            .or_else(|| text.parse::<u32>().ok().map(|value| value as i32))
            .or_else(|| text.parse::<f64>().ok().map(|value| value as i32))
    }
}
