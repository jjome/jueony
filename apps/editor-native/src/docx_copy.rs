use crate::{DocumentError, FileError};
use crate::{Paragraph, ReplaceText, TextPosition, TextRange, open};
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum DocxCopyError {
    InvalidSource,
    InvalidDocumentTarget,
    Import(&'static str),
    SourceChanged,
    Edit(DocumentError),
    SaveCopy(FileError),
}

pub(crate) fn file_path(path: &Path, failure: DocxCopyError) -> Result<std::path::PathBuf, DocxCopyError> {
    use std::{os::windows::ffi::OsStrExt, path::{Component, Prefix}};
    let resolved = std::path::absolute(path).map_err(|_| failure)?;
    if path.components().chain(resolved.components()).any(|component| match component {
        Component::Prefix(prefix) => matches!(prefix.kind(), Prefix::DeviceNS(_) | Prefix::Verbatim(_)),
        Component::Normal(name) => name.encode_wide().any(|unit| unit == u16::from(b':') || unit == 0),
        _ => false,
    }) {
        return Err(failure);
    }
    Ok(resolved)
}

use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{fs::OpenOptions, io::Read, os::windows::fs::{MetadataExt, OpenOptionsExt}, path::Path};

const MAX_SOURCE: usize = 16 * 1024 * 1024;
const MAX_TEXT: usize = 128 * 1024;
const MAX_PARAGRAPHS: usize = 256;
const LOSSES: &[&str] = &[
    "Text only: DOCX styles, fonts, numbering and page layout are omitted.",
    "Table cell paragraphs are flattened in document order; table structure is omitted.",
    "Images, shapes, text boxes, notes, headers, footers and embedded objects are omitted.",
    "Links, fields and tracked changes lose their semantics; removed text and alternate content are omitted.",
];

pub struct Reviewed {
    hash: String,
    paragraphs: Vec<String>,
}

impl Reviewed {
    pub fn load(source: &Path) -> Result<Self, DocxCopyError> {
        let bytes = read_source(source, "docx", MAX_SOURCE)?;
        validate_package(&bytes)?;
        let paragraphs = crate::temporary_references::extract_docx_paragraphs(&bytes)
            .map_err(|_| DocxCopyError::Import("Unsupported or malformed DOCX document."))?;
        if paragraphs.len() > MAX_PARAGRAPHS || paragraphs.iter().map(String::len).sum::<usize>() > MAX_TEXT {
            return Err(DocxCopyError::Import("DOCX exceeds the supported paragraph or text limit."));
        }
        if !paragraphs.iter().any(|text| !text.trim().is_empty()) {
            return Err(DocxCopyError::Import("The DOCX contains no supported body text."));
        }
        if paragraphs.iter().any(|text| text.chars().any(char::is_control)) {
            return Err(DocxCopyError::Import("DOCX text contains tabs, line breaks or other unsupported controls."));
        }
        Ok(Self { hash: format!("{:x}", Sha256::digest(&bytes)), paragraphs })
    }

    pub fn source_hash(&self) -> &str { &self.hash }

    pub fn paragraph_count(&self) -> usize { self.paragraphs.len() }

    pub fn losses(&self) -> &'static [&'static str] { LOSSES }

    pub fn report(&self) -> Value {
        json!({
            "source_format": "docx", "format": "hwpx", "source_sha256": self.hash,
            "paragraph_count": self.paragraphs.len(), "losses": LOSSES,
        })
    }
}

pub fn read_source(source: &Path, format: &str, limit: usize) -> Result<Vec<u8>, DocxCopyError> {
    let source = file_path(source, DocxCopyError::InvalidSource)?;
    if !extension(&source, format) {
        return Err(DocxCopyError::Import("The source extension does not match the import format."));
    }
    let file = OpenOptions::new().read(true).share_mode(1).custom_flags(0x0020_0000)
        .open(source).map_err(|_| DocxCopyError::Import("Cannot open the import source."))?;
    let metadata = file.metadata().map_err(|_| DocxCopyError::Import("Cannot inspect the import source."))?;
    if !metadata.is_file() || metadata.file_attributes() & 0x400 != 0 {
        return Err(DocxCopyError::Import("Use an ordinary file for the import source."));
    }
    let mut bytes = Vec::new();
    file.take(limit as u64 + 1).read_to_end(&mut bytes)
        .map_err(|_| DocxCopyError::Import("Cannot read the import source."))?;
    if bytes.len() > limit {
        return Err(DocxCopyError::Import("The source exceeds the import byte limit."));
    }
    Ok(bytes)
}

fn validate_package(bytes: &[u8]) -> Result<(), DocxCopyError> {
    const TYPES_NS: &str = "http://schemas.openxmlformats.org/package/2006/content-types";
    const DOCX_MAIN: &str = "application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml";
    const INVALID: DocxCopyError = DocxCopyError::Import("The ZIP is not a supported non-macro DOCX package.");
    let mut archive = zip::ZipArchive::new(std::io::Cursor::new(bytes)).map_err(|_| INVALID)?;
    if archive.file_names().any(|name| name.to_ascii_lowercase().ends_with("/vbaproject.bin")) {
        return Err(INVALID);
    }
    let mut xml = String::new();
    archive.by_name("[Content_Types].xml").map_err(|_| INVALID)?
        .take(64 * 1024 + 1).read_to_string(&mut xml).map_err(|_| INVALID)?;
    if xml.len() > 64 * 1024 {
        return Err(INVALID);
    }
    let doc = roxmltree::Document::parse(&xml).map_err(|_| INVALID)?;
    let root = doc.root_element();
    if !root.has_tag_name((TYPES_NS, "Types")) {
        return Err(INVALID);
    }
    let mut main = root.children().filter(|node| {
        node.has_tag_name((TYPES_NS, "Override")) && node.attribute("PartName") == Some("/word/document.xml")
    });
    if main.next().and_then(|node| node.attribute("ContentType")) != Some(DOCX_MAIN) || main.next().is_some() {
        return Err(INVALID);
    }
    Ok(())
}

pub fn extension(path: &Path, expected: &str) -> bool {
    path.extension().is_some_and(|value| value.eq_ignore_ascii_case(expected))
}

pub fn review(source: &Path) -> Result<Value, DocxCopyError> {
    Ok(Reviewed::load(source)?.report())
}

pub fn save(source: &Path, target: &Path, approved: &str) -> Result<Value, DocxCopyError> {
    let target = file_path(target, DocxCopyError::InvalidDocumentTarget)?;
    if !extension(&target, "hwpx") {
        return Err(DocxCopyError::Import("The new target must have the .hwpx extension."));
    }
    let reviewed = Reviewed::load(source)?;
    if !reviewed.hash.eq_ignore_ascii_case(approved) {
        return Err(DocxCopyError::SourceChanged);
    }
    let mut editor = open();
    let mut version = editor.create_document().map_err(DocxCopyError::Edit)?;
    let mut position = TextPosition { paragraph: Paragraph { section: 0, index: 0 }, byte: 0 };
    for (index, text) in reviewed.paragraphs.iter().enumerate() {
        if index != 0 {
            let split = editor.split_paragraph(version, position).map_err(DocxCopyError::Edit)?;
            version = split.version;
            position = split.caret;
        }
        version = editor.replace_text(ReplaceText {
            version, range: TextRange { paragraph: position.paragraph, bytes: 0..0 }, replacement: text,
        }).map_err(DocxCopyError::Edit)?;
        position.byte = text.len();
    }
    editor.save_new_file(version, target).map_err(DocxCopyError::SaveCopy)?;
    Ok(reviewed.report())
}
