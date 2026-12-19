use crate::docx_copy::{DocxCopyError as CopyError, file_path};
use crate::{Paragraph, TextPosition, docx_copy::{extension, read_source}, open};
use serde_json::{Value, json};
use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::{ffi::OsStr, ops::ControlFlow, path::Path};
use windows::{
    Graphics::Imaging::{BitmapAlphaMode, BitmapPixelFormat, SoftwareBitmap},
    Media::Ocr::OcrEngine,
    Storage::Streams::DataWriter,
};

#[allow(dead_code)]
#[path = "print_raster.rs"]
pub(crate) mod raster;

const RASTER_DPI: u32 = 144;
pub(crate) const MAX_OCR_PDF_BYTES: usize = 16 * 1024 * 1024;
const LOSSES: &[&str] = &[
    "Windows OCR can omit or misread text and misorder columns. Review the recognized text before approving.",
    "Only the selected page is recognized. Images, formatting, tables, links and annotations are omitted.",
    "The text is laid out again in a separate HWPX document and can span additional pages.",
];

#[derive(Clone, Copy)]
pub struct Request<'a> {
    source: &'a Path,
    page: u32,
    language: &'a str,
}

impl<'a> Request<'a> {
    pub fn parse(source: &'a OsStr, page: &OsStr, language: &'a OsStr) -> Result<Self, CopyError> {
        let page = page.to_str().filter(|value| value.bytes().all(|byte| byte.is_ascii_digit()))
            .and_then(|value| value.parse::<u32>().ok()).filter(|&value| value > 0)
            .ok_or(CopyError::Import("Use a positive page and a Windows OCR language tag."))?;
        let language = language.to_str().filter(|value| !value.is_empty() && value.len() <= 32
            && value.bytes().all(|byte| byte.is_ascii_alphanumeric() || byte == b'-'))
            .ok_or(CopyError::Import("Use a positive page and a Windows OCR language tag."))?;
        Ok(Self { source: Path::new(source), page, language })
    }
}

struct Reviewed {
    source_hash: String,
    text_hash: String,
    plan_hash: String,
    page: u32,
    language: String,
    text: String,
}

/// The packaged OCR worker's review report. Validate it against the source
/// snapshot before using any recognized text as a reference.
#[derive(Deserialize)]
pub struct OcrPage {
    pub page: u32,
    pub language: String,
    pub source_sha256: String,
    pub text_sha256: String,
    pub plan_sha256: String,
    pub recognized_text: String,
}

impl OcrPage {
    pub(crate) fn verifies(&self, bytes: &[u8]) -> bool {
        let text = &self.recognized_text;
        if self.page == 0 || self.language.is_empty() || self.language.len() > 32
            || !self.language.bytes().all(|byte| byte.is_ascii_alphanumeric() || byte == b'-')
            || text.trim().is_empty() || text.len() > 128 * 1024 || text.lines().count() > 256
            || text.chars().any(|ch| ch.is_control() && ch != '\n')
        {
            return false;
        }
        let source_hash = Sha256::digest(bytes);
        let text_hash = Sha256::digest(text.as_bytes());
        self.source_sha256 == format!("{source_hash:x}") && self.text_sha256 == format!("{text_hash:x}")
            && self.plan_sha256 == plan_digest(&source_hash, self.page, &self.language, &text_hash)
    }
}

fn plan_digest(source: &[u8], page: u32, language: &str, text: &[u8]) -> String {
    let mut plan = Sha256::new();
    plan.update(b"jueony-pdf-page-ocr-v1");
    plan.update(source);
    plan.update(page.to_le_bytes());
    plan.update((language.len() as u32).to_le_bytes());
    plan.update(language.as_bytes());
    plan.update(text);
    format!("{:x}", plan.finalize())
}

impl Reviewed {
    fn load(request: Request<'_>) -> Result<Self, CopyError> {
        let bytes = read_source(request.source, "pdf", MAX_OCR_PDF_BYTES)?;
        let source_hash = Sha256::digest(&bytes);
        let mut recognized = None;
        raster::render_pages(&bytes, request.page - 1..request.page, RASTER_DPI, |page| {
            recognized = Some(recognize(page, request.language));
            ControlFlow::Continue(())
        }).map_err(|error| match error {
            raster::PrintRasterError::InvalidPageRange => CopyError::Import("The selected OCR page is outside the PDF."),
            _ => CopyError::Import("The selected PDF page could not be rasterized for OCR."),
        })?;
        let (language, text) = recognized.ok_or(CopyError::Import("The selected PDF page could not be rasterized for OCR."))??;
        let text_hash = Sha256::digest(text.as_bytes());
        let plan_hash = plan_digest(&source_hash, request.page, &language, &text_hash);
        Ok(Self {
            source_hash: format!("{source_hash:x}"),
            text_hash: format!("{text_hash:x}"),
            plan_hash,
            page: request.page, language, text,
        })
    }

    fn report(&self) -> Value {
        json!({
            "source_format": "pdf", "format": "hwpx", "page": self.page, "language": self.language,
            "source_sha256": self.source_hash, "text_sha256": self.text_hash, "plan_sha256": self.plan_hash,
            "losses": LOSSES,
        })
    }
}

fn recognize(page: raster::PrintRasterPage, requested: &str) -> Result<(String, String), CopyError> {
    const FAILED: CopyError = CopyError::Import("Windows OCR could not recognize the selected page.");
    let windows_error = |_| FAILED;
    let languages = OcrEngine::AvailableRecognizerLanguages().map_err(windows_error)?;
    let mut selected = None;
    for language in languages {
        let tag = language.LanguageTag().map_err(windows_error)?.to_string_lossy();
        if tag.eq_ignore_ascii_case(requested) {
            selected = Some((language, tag));
            break;
        }
    }
    let (language, tag) = selected.ok_or(CopyError::Import("The requested Windows OCR language is not installed."))?;
    let max = OcrEngine::MaxImageDimension().map_err(windows_error)?;
    if page.width > max || page.height > max {
        return Err(CopyError::Import("The PDF raster exceeds the Windows OCR image dimension limit."));
    }
    let writer = DataWriter::new().map_err(windows_error)?;
    writer.WriteBytes(&page.bgrx).map_err(windows_error)?;
    let buffer = writer.DetachBuffer().map_err(windows_error)?;
    let bitmap = SoftwareBitmap::CreateCopyWithAlphaFromBuffer(
        &buffer, BitmapPixelFormat::Bgra8, page.width as i32, page.height as i32, BitmapAlphaMode::Ignore,
    ).map_err(windows_error)?;
    let engine = OcrEngine::TryCreateFromLanguage(&language).map_err(windows_error)?;
    let result = engine.RecognizeAsync(&bitmap).map_err(windows_error)?.join().map_err(windows_error)?;
    let mut text = String::new();
    for (index, line) in result.Lines().map_err(windows_error)?.into_iter().enumerate() {
        let line = line.Text().map_err(windows_error)?.to_string_lossy();
        if line.chars().any(char::is_control) || index >= 256 || text.len() + line.len() + 1 > 128 * 1024 {
            return Err(CopyError::Import("The recognized text exceeds the copy limits or contains unsupported controls."));
        }
        if index != 0 { text.push('\n'); }
        text.push_str(&line);
    }
    if text.trim().is_empty() {
        return Err(CopyError::Import("Windows OCR found no text on the selected PDF page."));
    }
    Ok((tag, text))
}

pub fn review(request: Request<'_>) -> Result<Value, CopyError> {
    let reviewed = Reviewed::load(request)?;
    let mut report = reviewed.report();
    report["recognized_text"] = json!(reviewed.text);
    Ok(report)
}

pub fn save(request: Request<'_>, target: &Path, digest: &str) -> Result<Value, CopyError> {
    let target = file_path(target, CopyError::InvalidDocumentTarget)?;
    if !extension(&target, "hwpx") {
        return Err(CopyError::Import("The new target must have the .hwpx extension."));
    }
    let reviewed = Reviewed::load(request)?;
    if !reviewed.plan_hash.eq_ignore_ascii_case(digest) {
        return Err(CopyError::Import("PDF bytes, OCR page, language or recognized text differ from the reviewed plan."));
    }
    let mut editor = open();
    let version = editor.create_document().map_err(CopyError::Edit)?;
    let start = TextPosition { paragraph: Paragraph { section: 0, index: 0 }, byte: 0 };
    let changed = editor.paste_body(version, start, start, &reviewed.text).map_err(CopyError::Edit)?;
    editor.save_new_file(changed.version, target).map_err(CopyError::SaveCopy)?;
    Ok(reviewed.report())
}
