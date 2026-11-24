use super::cli::{CliError, file_path};
use jueony_editor_native::{Paragraph, ReplaceText, TextPosition, TextRange, open};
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

struct Reviewed {
    hash: String,
    paragraphs: Vec<String>,
}

impl Reviewed {
    fn load(source: &Path) -> Result<Self, CliError> {
        let bytes = read_source(source, "docx", MAX_SOURCE)?;
        validate_package(&bytes)?;
        let paragraphs = jueony_editor_native::temporary_references::extract_docx_paragraphs(&bytes)
            .map_err(|_| CliError::Import("Unsupported or malformed DOCX document."))?;
        if paragraphs.len() > MAX_PARAGRAPHS || paragraphs.iter().map(String::len).sum::<usize>() > MAX_TEXT {
            return Err(CliError::Import("DOCX exceeds the supported paragraph or text limit."));
        }
        if !paragraphs.iter().any(|text| !text.trim().is_empty()) {
            return Err(CliError::Import("The DOCX contains no supported body text."));
        }
        if paragraphs.iter().any(|text| text.chars().any(char::is_control)) {
            return Err(CliError::Import("DOCX text contains tabs, line breaks or other unsupported controls."));
        }
        Ok(Self { hash: format!("{:x}", Sha256::digest(&bytes)), paragraphs })
    }

    fn report(&self) -> Value {
        json!({
            "source_format": "docx", "format": "hwpx", "source_sha256": self.hash,
            "paragraph_count": self.paragraphs.len(), "losses": LOSSES,
        })
    }
}

pub(super) fn read_source(source: &Path, format: &str, limit: usize) -> Result<Vec<u8>, CliError> {
    let source = file_path(source, CliError::InvalidSource)?;
    if !extension(&source, format) {
        return Err(CliError::Import("The source extension does not match the import format."));
    }
    let file = OpenOptions::new().read(true).share_mode(1).custom_flags(0x0020_0000)
        .open(source).map_err(|_| CliError::Import("Cannot open the import source."))?;
    let metadata = file.metadata().map_err(|_| CliError::Import("Cannot inspect the import source."))?;
    if !metadata.is_file() || metadata.file_attributes() & 0x400 != 0 {
        return Err(CliError::Import("Use an ordinary file for the import source."));
    }
    let mut bytes = Vec::new();
    file.take(limit as u64 + 1).read_to_end(&mut bytes)
        .map_err(|_| CliError::Import("Cannot read the import source."))?;
    if bytes.len() > limit {
        return Err(CliError::Import("The source exceeds the import byte limit."));
    }
    Ok(bytes)
}

fn validate_package(bytes: &[u8]) -> Result<(), CliError> {
    const TYPES_NS: &str = "http://schemas.openxmlformats.org/package/2006/content-types";
    const DOCX_MAIN: &str = "application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml";
    const INVALID: CliError = CliError::Import("The ZIP is not a supported non-macro DOCX package.");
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

pub(super) fn extension(path: &Path, expected: &str) -> bool {
    path.extension().is_some_and(|value| value.eq_ignore_ascii_case(expected))
}

pub(super) fn review(source: &Path) -> Result<Value, CliError> {
    Ok(Reviewed::load(source)?.report())
}

pub(super) fn save(source: &Path, target: &Path, approved: &str) -> Result<Value, CliError> {
    let target = file_path(target, CliError::InvalidDocumentTarget)?;
    if !extension(&target, "hwpx") {
        return Err(CliError::Import("The new target must have the .hwpx extension."));
    }
    let reviewed = Reviewed::load(source)?;
    if !reviewed.hash.eq_ignore_ascii_case(approved) {
        return Err(CliError::SourceChanged);
    }
    let mut editor = open();
    let mut version = editor.create_document().map_err(CliError::Edit)?;
    let mut position = TextPosition { paragraph: Paragraph { section: 0, index: 0 }, byte: 0 };
    for (index, text) in reviewed.paragraphs.iter().enumerate() {
        if index != 0 {
            let split = editor.split_paragraph(version, position).map_err(CliError::Edit)?;
            version = split.version;
            position = split.caret;
        }
        version = editor.replace_text(ReplaceText {
            version, range: TextRange { paragraph: position.paragraph, bytes: 0..0 }, replacement: text,
        }).map_err(CliError::Edit)?;
        position.byte = text.len();
    }
    editor.save_new_file(version, target).map_err(CliError::SaveCopy)?;
    Ok(reviewed.report())
}

#[cfg(test)]
#[path = "../../../tests/support/word_fixture.rs"]
mod fixture;

#[cfg(test)]
mod tests {
    use super::*;
    use jueony_editor_native::FileError;
    use std::fs;

    #[test]
    fn approved_docx_text_reopens_and_failures_preserve_both_files() {
        let folder = tempfile::tempdir().unwrap();
        let source = folder.path().join("source.docx");
        let target = folder.path().join("copy.hwpx");
        let text = fixture::XML.replace("<w:tab/>", "").replace("<w:br/>", "");
        let bytes = fixture::package(&text);
        fs::write(&source, &bytes).unwrap();
        let permissions = fs::metadata(&source).unwrap().permissions();
        let mut readonly = permissions.clone();
        readonly.set_readonly(true);
        fs::set_permissions(&source, readonly).unwrap();
        let preview = review(&source).unwrap();
        assert_eq!(preview["paragraph_count"], 3);
        assert!(preview["losses"].as_array().unwrap().iter().any(|loss| loss.as_str().unwrap().contains("table structure")));
        let hash = preview["source_sha256"].as_str().unwrap();
        assert_eq!(save(&source, &target, &"0".repeat(64)), Err(CliError::SourceChanged));
        assert!(save(&source, &source, hash).is_err());
        assert!(!target.exists());
        save(&source, &target, hash).unwrap();
        let mut editor = open();
        let document = editor.open_file(target.clone()).unwrap();
        for (index, expected) in ["미선택 예산 & 😀", "", "앞 예산 & 😀뒤다음 줄"].into_iter().enumerate() {
            assert_eq!(editor.paragraph(document, Paragraph { section: 0, index }).unwrap(), expected);
        }
        let saved = fs::read(&target).unwrap();
        assert!(!fs::metadata(&target).unwrap().permissions().readonly());
        assert_eq!(save(&source, &target, hash), Err(CliError::SaveCopy(FileError::TargetExists)));
        assert_eq!(fs::read(&target).unwrap(), saved);
        assert_eq!(fs::read(&source).unwrap(), bytes);
        assert!(fs::metadata(&source).unwrap().permissions().readonly());
        fs::set_permissions(&source, permissions).unwrap();

        let unsupported = folder.path().join("controls.docx");
        let rejected = folder.path().join("rejected.hwpx");
        let controls = fixture::package(fixture::XML);
        fs::write(&unsupported, &controls).unwrap();
        assert!(review(&unsupported).is_err());
        assert!(save(&unsupported, &rejected, &format!("{:x}", Sha256::digest(&controls))).is_err());
        assert_eq!(fs::read(&unsupported).unwrap(), controls);
        assert!(!rejected.exists());
    }
}
