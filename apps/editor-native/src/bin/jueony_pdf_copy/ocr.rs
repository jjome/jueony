use super::{cli::{CliError, file_path}, docx_copy::cli_error};
use jueony_editor_native::{Paragraph, TextPosition, docx_copy::{extension, read_source}, open};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{ffi::OsStr, ops::ControlFlow, path::Path};
use windows::{
    Graphics::Imaging::{BitmapAlphaMode, BitmapPixelFormat, SoftwareBitmap},
    Media::Ocr::OcrEngine,
    Storage::Streams::DataWriter,
};

#[path = "../../print_raster.rs"]
mod raster;

const RASTER_DPI: u32 = 144;
const LOSSES: &[&str] = &[
    "Windows OCR can omit or misread text and misorder columns. Review the recognized text before approving.",
    "Only the selected page is recognized. Images, formatting, tables, links and annotations are omitted.",
    "The text is laid out again in a separate HWPX document and can span additional pages.",
];

pub(super) struct Request<'a> {
    source: &'a Path,
    page: u32,
    language: &'a str,
}

impl<'a> Request<'a> {
    pub(super) fn parse(source: &'a OsStr, page: &OsStr, language: &'a OsStr) -> Result<Self, CliError> {
        let page = page.to_str().filter(|value| value.bytes().all(|byte| byte.is_ascii_digit()))
            .and_then(|value| value.parse::<u32>().ok()).filter(|&value| value > 0)
            .ok_or(CliError::Usage)?;
        let language = language.to_str().filter(|value| !value.is_empty() && value.len() <= 32
            && value.bytes().all(|byte| byte.is_ascii_alphanumeric() || byte == b'-'))
            .ok_or(CliError::Usage)?;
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

impl Reviewed {
    fn load(request: Request<'_>) -> Result<Self, CliError> {
        let bytes = read_source(request.source, "pdf", 16 * 1024 * 1024).map_err(cli_error)?;
        let source_hash = Sha256::digest(&bytes);
        let mut recognized = None;
        raster::render_pages(&bytes, request.page - 1..request.page, RASTER_DPI, |page| {
            recognized = Some(recognize(page, request.language));
            ControlFlow::Continue(())
        }).map_err(|error| match error {
            raster::PrintRasterError::InvalidPageRange => CliError::Import("The selected OCR page is outside the PDF."),
            _ => CliError::Import("The selected PDF page could not be rasterized for OCR."),
        })?;
        let (language, text) = recognized.ok_or(CliError::Import("The selected PDF page could not be rasterized for OCR."))??;
        let text_hash = Sha256::digest(text.as_bytes());
        let mut plan = Sha256::new();
        plan.update(b"jueony-pdf-page-ocr-v1");
        plan.update(source_hash);
        plan.update(request.page.to_le_bytes());
        plan.update((language.len() as u32).to_le_bytes());
        plan.update(language.as_bytes());
        plan.update(text_hash);
        Ok(Self {
            source_hash: format!("{source_hash:x}"),
            text_hash: format!("{text_hash:x}"),
            plan_hash: format!("{:x}", plan.finalize()),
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

fn recognize(page: raster::PrintRasterPage, requested: &str) -> Result<(String, String), CliError> {
    const FAILED: CliError = CliError::Import("Windows OCR could not recognize the selected page.");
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
    let (language, tag) = selected.ok_or(CliError::Import("The requested Windows OCR language is not installed."))?;
    let max = OcrEngine::MaxImageDimension().map_err(windows_error)?;
    if page.width > max || page.height > max {
        return Err(CliError::Import("The PDF raster exceeds the Windows OCR image dimension limit."));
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
            return Err(CliError::Import("The recognized text exceeds the copy limits or contains unsupported controls."));
        }
        if index != 0 { text.push('\n'); }
        text.push_str(&line);
    }
    if text.trim().is_empty() {
        return Err(CliError::Import("Windows OCR found no text on the selected PDF page."));
    }
    Ok((tag, text))
}

pub(super) fn review(request: Request<'_>) -> Result<Value, CliError> {
    let reviewed = Reviewed::load(request)?;
    let mut report = reviewed.report();
    report["recognized_text"] = json!(reviewed.text);
    Ok(report)
}

pub(super) fn save(request: Request<'_>, target: &Path, digest: &str) -> Result<Value, CliError> {
    let target = file_path(target, CliError::InvalidDocumentTarget)?;
    if !extension(&target, "hwpx") {
        return Err(CliError::Import("The new target must have the .hwpx extension."));
    }
    let reviewed = Reviewed::load(request)?;
    if !reviewed.plan_hash.eq_ignore_ascii_case(digest) {
        return Err(CliError::Import("PDF bytes, OCR page, language or recognized text differ from the reviewed plan."));
    }
    let mut editor = open();
    let version = editor.create_document().map_err(CliError::Edit)?;
    let start = TextPosition { paragraph: Paragraph { section: 0, index: 0 }, byte: 0 };
    let changed = editor.paste_body(version, start, start, &reviewed.text).map_err(CliError::Edit)?;
    editor.save_new_file(changed.version, target).map_err(CliError::SaveCopy)?;
    Ok(reviewed.report())
}
