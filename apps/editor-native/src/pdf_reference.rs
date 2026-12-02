//! Read-only PDF text extraction and literal search with page and UTF-8 byte addresses.
use std::{
    fmt,
    io::{self, Read, Write},
    ops::Range,
    os::windows::process::CommandExt,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    thread,
    time::{Duration, Instant},
};

use sha2::{Digest, Sha256};

const MAX_PDF_BYTES: usize = 32 * 1024 * 1024;
const MAX_TEXT_BYTES: usize = 16 * 1024 * 1024;
const MAX_PAGES: usize = 1024;
const MAX_MATCHES: usize = 64;
const EXTRACTION_TIMEOUT: Duration = Duration::from_secs(30);
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

#[derive(Debug)]
pub enum PdfReferenceError {
    InvalidToolPath,
    InvalidPdf,
    InvalidOutput,
    InvalidQuery,
    LimitReached,
    Timeout,
    ExtractionFailed(Option<i32>),
    StaleCitation,
    Io(io::Error),
}

impl fmt::Display for PdfReferenceError {
    fn fmt(&self, output: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidToolPath => output.write_str("PDF 추출 도구의 절대 경로를 확인하세요."),
            Self::InvalidPdf => output.write_str("PDF 원본 형식을 확인하세요."),
            Self::InvalidOutput => output.write_str("PDF 추출 결과에서 텍스트와 페이지를 읽을 수 없습니다."),
            Self::InvalidQuery => output.write_str("검색할 내용을 입력하세요."),
            Self::LimitReached => output.write_str("PDF 크기, 페이지 또는 텍스트 한도를 초과했습니다."),
            Self::Timeout => output.write_str("PDF 텍스트 추출 시간이 초과되었습니다."),
            Self::ExtractionFailed(code) => write!(output, "PDF 텍스트 추출에 실패했습니다 ({code:?})."),
            Self::StaleCitation => output.write_str("PDF 원문이 바뀌었습니다. 인용문을 다시 선택하세요."),
            Self::Io(error) => write!(output, "PDF 텍스트를 읽을 수 없습니다. {error}"),
        }
    }
}

impl std::error::Error for PdfReferenceError {}

/// Uses an application-configured, trusted Poppler pdftotext executable.
pub struct PopplerPdfExtractor {
    executable: PathBuf,
}

impl PopplerPdfExtractor {
    pub fn new(executable: &Path) -> Result<Self, PdfReferenceError> {
        if !executable.is_absolute() {
            return Err(PdfReferenceError::InvalidToolPath);
        }
        Ok(Self { executable: executable.to_owned() })
    }

    pub fn extract(&self, source: &[u8]) -> Result<PdfReferenceIndex, PdfReferenceError> {
        let fingerprint = pdf_fingerprint(source)?;
        self.extract_with_fingerprint(source, fingerprint)
    }

    fn extract_with_fingerprint(
        &self, source: &[u8], fingerprint: [u8; 32],
    ) -> Result<PdfReferenceIndex, PdfReferenceError> {
        // The child reads an immutable copy, so the digest and extracted text always
        // describe the same bytes even if the user's original file changes.
        let mut input = tempfile::NamedTempFile::new().map_err(PdfReferenceError::Io)?;
        input.write_all(source).map_err(PdfReferenceError::Io)?;
        let input = input.into_temp_path();
        let mut child = Command::new(&self.executable)
            .creation_flags(CREATE_NO_WINDOW)
            .args(["-enc", "UTF-8", "-eol", "unix", "-l"])
            .arg((MAX_PAGES + 1).to_string())
            .arg(&*input)
            .arg("-")
            .stdin(Stdio::null())
            .stderr(Stdio::null())
            .stdout(Stdio::piped())
            .spawn()
            .map_err(PdfReferenceError::Io)?;
        let stdout = child.stdout.take().expect("stdout was configured as a pipe");
        let reader = thread::Builder::new().spawn(move || {
            let mut output = Vec::new();
            stdout.take(MAX_TEXT_BYTES as u64 + 1).read_to_end(&mut output)?;
            Ok::<_, io::Error>(output)
        });
        let started = Instant::now();
        let status = match &reader {
            Err(_) => Err(PdfReferenceError::InvalidOutput),
            Ok(_) => loop {
                match child.try_wait() {
                    Ok(Some(status)) => break Ok(status),
                    Err(error) => break Err(PdfReferenceError::Io(error)),
                    Ok(None) if started.elapsed() >= EXTRACTION_TIMEOUT => break Err(PdfReferenceError::Timeout),
                    Ok(None) => thread::sleep(Duration::from_millis(10)),
                }
            },
        };
        if status.is_err() {
            let _ = child.kill();
            let _ = child.wait();
        }
        let output = reader.map_err(PdfReferenceError::Io)?.join()
            .map_err(|_| PdfReferenceError::InvalidOutput)?.map_err(PdfReferenceError::Io)?;
        if output.len() > MAX_TEXT_BYTES {
            return Err(PdfReferenceError::LimitReached);
        }
        let status = status?;
        if !status.success() {
            return Err(PdfReferenceError::ExtractionFailed(status.code()));
        }
        let text = String::from_utf8(output).map_err(|_| PdfReferenceError::InvalidOutput)?;
        // pdftotext emits a form feed after each page, including an empty last page.
        if !text.ends_with('\x0c') {
            return Err(PdfReferenceError::InvalidOutput);
        }
        let pages: Vec<_> = text.split_terminator('\x0c').map(str::to_owned).collect();
        if pages.len() > MAX_PAGES {
            return Err(PdfReferenceError::LimitReached);
        }
        Ok(PdfReferenceIndex { fingerprint, pages })
    }
}

/// A snapshot of extracted text. Its owner supplies the current document bytes at read time.
pub struct PdfReferenceIndex {
    fingerprint: [u8; 32],
    pages: Vec<String>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PdfCitation {
    fingerprint: [u8; 32],
    page: usize,
    bytes: Range<usize>,
}

impl PdfCitation {
    /// Page number as displayed in a PDF reader, starting at 1.
    pub fn page(&self) -> usize {
        self.page
    }

    pub fn bytes(&self) -> Range<usize> {
        self.bytes.clone()
    }
}

pub struct PdfMatches {
    pub citations: Vec<PdfCitation>,
    pub has_more: bool,
}

impl PdfReferenceIndex {
    pub(crate) fn from_ocr_page(source: &[u8], page: u32, text: String) -> Result<Self, PdfReferenceError> {
        let page = page as usize;
        if !(1..=MAX_PAGES).contains(&page) {
            return Err(PdfReferenceError::LimitReached);
        }
        let fingerprint = pdf_fingerprint(source)?;
        let mut pages = vec![String::new(); page];
        pages[page - 1] = text;
        Ok(Self { fingerprint, pages })
    }

    pub(crate) fn text_bytes(&self) -> usize {
        self.pages.iter().map(String::len).sum()
    }

    /// Takes the extracted pages in Poppler order, including empty pages.
    pub fn into_pages(self) -> Vec<String> {
        self.pages
    }

    pub fn page_count(&self) -> usize {
        self.pages.len()
    }

    pub(crate) fn page_text(&self, page: usize) -> Option<&str> {
        self.pages.get(page.checked_sub(1)?).map(String::as_str)
    }

    /// Replace this snapshot only after successful extraction of changed bytes.
    pub fn refresh(&mut self, source: &[u8], extractor: &PopplerPdfExtractor) -> Result<bool, PdfReferenceError> {
        let fingerprint = pdf_fingerprint(source)?;
        if self.fingerprint == fingerprint {
            return Ok(false);
        }
        *self = extractor.extract_with_fingerprint(source, fingerprint)?;
        Ok(true)
    }

    pub fn find(&self, needle: &str) -> Result<PdfMatches, PdfReferenceError> {
        if needle.trim().is_empty() {
            return Err(PdfReferenceError::InvalidQuery);
        }
        let mut citations = Vec::new();
        for (page, text) in self.pages.iter().enumerate() {
            for (start, found) in text.match_indices(needle) {
                if citations.len() == MAX_MATCHES {
                    return Ok(PdfMatches { citations, has_more: true });
                }
                citations.push(PdfCitation {
                    fingerprint: self.fingerprint,
                    page: page + 1,
                    bytes: start..start + found.len(),
                });
            }
        }
        Ok(PdfMatches { citations, has_more: false })
    }

    pub fn read(&self, current_source: &[u8], citation: &PdfCitation) -> Result<&str, PdfReferenceError> {
        if citation.fingerprint != self.fingerprint || pdf_fingerprint(current_source).ok() != Some(self.fingerprint) {
            return Err(PdfReferenceError::StaleCitation);
        }
        self.page_text(citation.page).and_then(|page| page.get(citation.bytes.clone()))
            .ok_or(PdfReferenceError::StaleCitation)
    }
}

fn pdf_fingerprint(source: &[u8]) -> Result<[u8; 32], PdfReferenceError> {
    if source.len() > MAX_PDF_BYTES {
        return Err(PdfReferenceError::LimitReached);
    }
    if !source.starts_with(b"%PDF-") {
        return Err(PdfReferenceError::InvalidPdf);
    }
    Ok(Sha256::digest(source).into())
}

#[cfg(test)]
#[path = "pdf_reference_tests.rs"]
pub(crate) mod tests;
