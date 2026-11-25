use super::cli::CliError;
use jueony_editor_native::docx_copy::{self, DocxCopyError};
use serde_json::Value;
use std::path::Path;

pub(super) use docx_copy::extension;

fn cli_error(error: DocxCopyError) -> CliError {
    match error {
        DocxCopyError::InvalidSource => CliError::InvalidSource,
        DocxCopyError::InvalidDocumentTarget => CliError::InvalidDocumentTarget,
        DocxCopyError::Import(message) => CliError::Import(message),
        DocxCopyError::SourceChanged => CliError::SourceChanged,
        DocxCopyError::Edit(error) => CliError::Edit(error),
        DocxCopyError::SaveCopy(error) => CliError::SaveCopy(error),
    }
}

pub(super) fn read_source(source: &Path, format: &str, limit: usize) -> Result<Vec<u8>, CliError> {
    docx_copy::read_source(source, format, limit).map_err(cli_error)
}

pub(super) fn review(source: &Path) -> Result<Value, CliError> {
    docx_copy::review(source).map_err(cli_error)
}

pub(super) fn save(source: &Path, target: &Path, approved: &str) -> Result<Value, CliError> {
    docx_copy::save(source, target, approved).map_err(cli_error)
}

#[cfg(test)]
#[path = "../../../tests/support/word_fixture.rs"]
mod fixture;

#[cfg(test)]
mod tests {
    use super::*;
    use jueony_editor_native::{FileError, Paragraph, open};
    use sha2::{Digest, Sha256};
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
