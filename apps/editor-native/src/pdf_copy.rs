pub use crate::docx_copy::DocxCopyError as PdfCopyError;
use crate::docx_copy::{read_source, extension, file_path};
use crate::{Paragraph, ReplaceText, TextPosition, TextRange, open, pdf_reference::PopplerPdfExtractor};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::path::Path;

/// The text-only import response, also consumed by the CLI error renderer.
pub const NO_EXTRACTABLE_TEXT: &str = "The PDF contains no extractable text; OCR is unavailable.";

const LOSSES: &[&str] = &[
    "Text only: uses Poppler extraction order, which may differ from visual reading order.",
    "Original geometry, formatting, tables, columns, images, links, forms and annotations are omitted.",
    "No OCR. Pages without extractable text are listed and become empty page starts.",
    "Original page starts are marked with page breaks; text can reflow onto additional output pages.",
];

pub struct Reviewed {
    source_hash: String,
    plan_hash: String,
    pages: Vec<Vec<String>>,
    empty_pages: Vec<usize>,
}

impl Reviewed {
    fn load_with_extractor(source: &Path, extractor: &PopplerPdfExtractor) -> Result<Self, PdfCopyError> {
        let bytes = read_source(source, "pdf", 32 * 1024 * 1024)?;
        let index = extractor.extract(&bytes)
            .map_err(|_| PdfCopyError::Import("PDF extraction failed or exceeded the extractor limits."))?;
        let source_hash = Sha256::digest(&bytes);
        let mut plan = Sha256::new();
        plan.update(b"jueony-pdf-text-copy-v1");
        plan.update(source_hash);
        let mut pages = Vec::new();
        let mut empty_pages = Vec::new();
        let mut line_count = 0;
        let mut byte_count = 0;
        for (index, text) in index.into_pages().into_iter().enumerate() {
            plan.update((text.len() as u64).to_le_bytes());
            plan.update(text.as_bytes());
            let lines = if text.trim().is_empty() {
                empty_pages.push(index + 1);
                vec![String::new()]
            } else {
                text.lines().map(str::to_owned).collect::<Vec<_>>()
            };
            line_count += lines.len();
            byte_count += text.len();
            if index >= 64 || line_count > 256 || byte_count > 128 * 1024 {
                return Err(PdfCopyError::Import("PDF exceeds 64 pages, 256 lines or 128 KiB of extracted text."));
            }
            if lines.iter().any(|line| line.chars().any(char::is_control)) {
                return Err(PdfCopyError::Import("PDF text contains unsupported control characters."));
            }
            pages.push(lines);
        }
        if pages.len() == empty_pages.len() {
            return Err(PdfCopyError::Import(NO_EXTRACTABLE_TEXT));
        }
        Ok(Self { source_hash: format!("{source_hash:x}"), plan_hash: format!("{:x}", plan.finalize()), pages, empty_pages })
    }

    pub fn load(source: &Path) -> Result<Self, PdfCopyError> {
        Self::load_with_extractor(source, &extractor()?)
    }

    pub fn source_hash(&self) -> &str { &self.source_hash }

    pub fn plan_hash(&self) -> &str { &self.plan_hash }

    pub fn page_count(&self) -> usize { self.pages.len() }

    pub fn empty_pages(&self) -> &[usize] { &self.empty_pages }

    pub fn report(&self) -> Value {
        json!({
            "source_format":"pdf", "format":"hwpx", "source_sha256":self.source_hash,
            "plan_sha256":self.plan_hash, "source_page_count":self.pages.len(),
            "empty_source_pages":self.empty_pages, "losses":LOSSES,
        })
    }

    fn save(&self, target: &Path, approval: &str) -> Result<Value, PdfCopyError> {
        let target = file_path(target, PdfCopyError::InvalidDocumentTarget)?;
        if !extension(&target, "hwpx") {
            return Err(PdfCopyError::Import("The new target must have the .hwpx extension."));
        }
        if !self.plan_hash.eq_ignore_ascii_case(approval) {
            return Err(PdfCopyError::SourceChanged);
        }
        let mut editor = open();
        let mut version = editor.create_document().map_err(PdfCopyError::Edit)?;
        let mut at = TextPosition { paragraph: Paragraph { section: 0, index: 0 }, byte: 0 };
        for (page, lines) in self.pages.iter().enumerate() {
            for (line, text) in lines.iter().enumerate() {
                let next = if line != 0 {
                    Some(editor.split_paragraph(version, at))
                } else if page != 0 {
                    Some(editor.insert_page_break(version, at))
                } else {
                    None
                };
                if let Some(next) = next {
                    let next = next.map_err(PdfCopyError::Edit)?;
                    version = next.version;
                    at = next.caret;
                }
                version = editor.replace_text(ReplaceText {
                    version, range: TextRange { paragraph: at.paragraph, bytes: 0..0 }, replacement: text,
                }).map_err(PdfCopyError::Edit)?;
                at.byte = text.len();
            }
        }
        editor.save_new_file(version, target).map_err(PdfCopyError::SaveCopy)?;
        Ok(self.report())
    }
}

fn extractor() -> Result<PopplerPdfExtractor, PdfCopyError> {
    let tool = std::env::var_os("JUEONY_PDFTOTEXT")
        .ok_or(PdfCopyError::Import("Set JUEONY_PDFTOTEXT to an installed, trusted pdftotext executable."))?;
    PopplerPdfExtractor::new(Path::new(&tool)).map_err(|_| PdfCopyError::Import("Use an absolute JUEONY_PDFTOTEXT path."))
}

pub fn review(source: &Path) -> Result<Value, PdfCopyError> {
    Ok(Reviewed::load(source)?.report())
}

pub fn save(source: &Path, target: &Path, approval: &str) -> Result<Value, PdfCopyError> {
    Reviewed::load(source)?.save(target, approval)
}


#[cfg(test)]
mod tests {
    use super::*;
    use crate::FileError;
    use std::fs;

    #[test]
    #[ignore = "requires JUEONY_PDFTOTEXT and an isolated synthetic JUEONY_IMPORT_TEST_PDF fixture"]
    fn approved_readonly_pdf_import_preserves_source_and_occupied_target() {
        let fixture = std::env::var_os("JUEONY_IMPORT_TEST_PDF").unwrap();
        let folder = tempfile::tempdir().unwrap();
        let source = folder.path().join("source.pdf");
        let target = folder.path().join("copy.hwpx");
        let original = fs::read(fixture).unwrap();
        fs::write(&source, &original).unwrap();
        let permissions = fs::metadata(&source).unwrap().permissions();
        let mut readonly = permissions.clone();
        readonly.set_readonly(true);
        fs::set_permissions(&source, readonly).unwrap();
        let plan = review(&source).unwrap();
        let hash = plan["plan_sha256"].as_str().unwrap();
        assert!(save(&source, &target, &"0".repeat(64)).is_err());
        assert!(!target.exists());
        save(&source, &target, hash).unwrap();
        let written = fs::read(&target).unwrap();
        assert!(!fs::metadata(&target).unwrap().permissions().readonly());
        let mut editor = open();
        let version = editor.open_file(target.clone()).unwrap();
        assert!(editor.page_layout(version, 0..1).unwrap().total_pages > 0);
        assert_eq!(save(&source, &target, hash), Err(PdfCopyError::SaveCopy(FileError::TargetExists)));
        assert_eq!(fs::read(&target).unwrap(), written);
        assert_eq!(fs::read(&source).unwrap(), original);
        assert!(fs::metadata(&source).unwrap().permissions().readonly());
        fs::set_permissions(&source, permissions).unwrap();
    }

    #[test]
    fn page_boundaries_and_empty_pages_survive_reopening_without_clobbering() {
        let folder = tempfile::tempdir().unwrap();
        let target = folder.path().join("copy.hwpx");
        let reviewed = Reviewed {
            source_hash: "source".into(), plan_hash: "approval".into(),
            pages: vec![
                vec![String::new()],
                vec!["첫째 줄 🧭".into(), "둘째 줄".into()],
                vec![String::new()],
                vec![String::new()],
                vec!["마지막 본문".into()],
                vec![String::new()],
            ],
            empty_pages: vec![1, 3, 4, 6],
        };
        assert!(reviewed.save(&target, "stale").is_err());
        assert!(!target.exists());
        reviewed.save(&target, "approval").unwrap();
        let original = fs::read(&target).unwrap();
        let mut editor = open();
        let version = editor.open_file(target.clone()).unwrap();
        let layout = editor.page_layout(version, 0..6).unwrap();
        assert_eq!(layout.total_pages, 6);
        let text = |index: usize| layout.pages[index].text.iter().map(|run| run.text.as_str()).collect::<String>();
        assert!(text(1).contains("첫째 줄 🧭둘째 줄"));
        for empty in [0, 2, 3, 5] { assert!(text(empty).trim().is_empty()); }
        assert!(text(4).contains("마지막 본문"));
        assert!(matches!(reviewed.save(&target, "approval"), Err(PdfCopyError::SaveCopy(_))));
        assert_eq!(fs::read(target).unwrap(), original);
    }

    /// G129: PDF pages keep their order, each source page starts a new output page, and the copy
    /// uses the default paper in one section — PDF page geometry is a disclosed loss, because the
    /// text extractor returns no page sizes.
    #[test]
    fn g129_pdf_copy_keeps_page_order_on_disclosed_default_paper() {
        use crate::{DocumentError, PageOrientation, Paragraph};
        assert!(LOSSES.iter().any(|loss| loss.starts_with("Original geometry")));
        assert!(LOSSES.iter().any(|loss| loss.contains("reading order")));
        let folder = tempfile::tempdir().unwrap();
        let target = folder.path().join("ordered.hwpx");
        let pages = [["첫 쪽 가", "첫 쪽 나"], ["둘째 쪽 다", "둘째 쪽 라"], ["셋째 쪽 마", "셋째 쪽 바"]];
        let reviewed = Reviewed {
            source_hash: "source".into(), plan_hash: "approval".into(),
            pages: pages.iter().map(|lines| lines.iter().map(|line| (*line).to_owned()).collect()).collect(),
            empty_pages: Vec::new(),
        };
        reviewed.save(&target, "approval").unwrap();

        let defaults = {
            let mut blank = open();
            let version = blank.create_document().unwrap();
            blank.section_page_setup(version, 0).unwrap()
        };
        let mut editor = open();
        let version = editor.open_file(target).unwrap();
        assert_eq!(editor.section_page_setup(version, 0).unwrap(), defaults);
        assert_eq!(defaults.orientation, PageOrientation::Portrait);
        assert_eq!(editor.section_page_setup(version, 1), Err(DocumentError::InvalidRange));
        // Lines follow the extraction order across the page starts.
        let lines: Vec<String> = (0..)
            .map_while(|index| editor.paragraph(version, Paragraph { section: 0, index }).ok().map(str::to_owned))
            .filter(|line| !line.is_empty()).collect();
        assert_eq!(lines, pages.concat());
        let layout = editor.page_layout(version, 0..3).unwrap();
        assert_eq!(layout.total_pages, 3);
        for (index, page) in layout.pages.iter().enumerate() {
            let text = page.text.iter().map(|run| run.text.as_str()).collect::<String>();
            assert!(text.contains(pages[index][0]) && text.contains(pages[index][1]), "page {index}: {text}");
            assert!((page.size.width - f64::from(defaults.paper_width.0) / 75.0).abs() < 0.05, "page {index}");
            assert!((page.size.height - f64::from(defaults.paper_height.0) / 75.0).abs() < 0.05, "page {index}");
        }
    }
}
