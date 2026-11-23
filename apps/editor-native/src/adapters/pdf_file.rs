use std::path::PathBuf;

use super::{FileError, map_file_error};
use crate::native_storage::write_new_output;

/// Creates a new PDF output file and verifies the written bytes and physical file identity.
pub(crate) fn write_new_pdf(path: PathBuf, bytes: &[u8]) -> Result<PathBuf, FileError> {
    if !path.is_absolute() || !path.extension().is_some_and(|extension| extension.eq_ignore_ascii_case("pdf")) {
        return Err(FileError::InvalidTarget);
    }
    // This boundary writes the engine's output. The PDF writer owns document structure and text.
    if !bytes.starts_with(b"%PDF-") || !bytes.trim_ascii_end().ends_with(b"%%EOF") {
        return Err(FileError::FormatMismatch);
    }
    write_new_output(&path, bytes).map_err(|error| map_file_error(&error, FileError::WriteFailed))?;
    Ok(path)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    const ENGINE_OUTPUT: &[u8] = b"%PDF-1.7\n% synthetic envelope for the file writer\n%%EOF\n";

    #[test]
    fn requires_an_absolute_pdf_target_and_complete_engine_output() {
        let directory = tempfile::tempdir().unwrap();
        assert_eq!(write_new_pdf("relative.pdf".into(), ENGINE_OUTPUT), Err(FileError::InvalidTarget));
        let wrong = directory.path().join("문서.hwpx");
        assert_eq!(write_new_pdf(wrong, ENGINE_OUTPUT), Err(FileError::InvalidTarget));
        let path = directory.path().join("출력.pdf");
        for bytes in [b"".as_slice(), b"not a PDF\n%%EOF\n", b"%PDF-1.7\n"] {
            assert_eq!(write_new_pdf(path.clone(), bytes), Err(FileError::FormatMismatch));
        }
        assert_eq!(fs::read_dir(directory.path()).unwrap().count(), 0);
    }

    #[test]
    fn writes_exact_bytes_and_refuses_to_replace_an_existing_pdf() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("인쇄 원고.PDF");
        assert_eq!(write_new_pdf(path.clone(), ENGINE_OUTPUT).unwrap(), path);
        assert_eq!(fs::read(&path).unwrap(), ENGINE_OUTPUT);
        let replacement = b"%PDF-1.7\n% later output\n%%EOF";
        assert_eq!(write_new_pdf(path.clone(), replacement), Err(FileError::TargetExists));
        assert_eq!(fs::read(&path).unwrap(), ENGINE_OUTPUT);
        assert_eq!(fs::read_dir(directory.path()).unwrap().count(), 1);
    }
}
