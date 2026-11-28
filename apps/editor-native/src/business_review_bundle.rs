use std::{
    collections::HashSet,
    ffi::OsStr,
    fs::File,
    io::{self, Cursor, Read, Write},
    path::{Path, PathBuf},
};

use serde::Serialize;
use sha2::{Digest, Sha256};
use zip::{ZipWriter, write::SimpleFileOptions};

use crate::file_storage::{FileBinding, bytes_format};
use crate::native_storage::write_new_output;
use crate::view_preferences::{DocumentContentFingerprint, VerifiedViewSource};
use crate::workspaces::{CheckedDirectory, FolderRelativePath, LinkedFileIdentity};

#[path = "business_review_bundle_reader.rs"]
mod reader;
pub use reader::{BusinessReviewArchive, ReviewArchiveOutcome, VerifiedBusinessReviewBundle};

const MAX_BYTES: u64 = 50_000_000;
const MANIFEST: &str = "검토 기록.json";
pub const MAX_REVIEW_ATTACHMENTS: usize = 20;

pub struct BusinessReviewDocument(ReviewInput);

impl BusinessReviewDocument {
    pub fn capture(verified: &VerifiedViewSource) -> io::Result<Self> {
        let name = archive_name(&verified.path)?;
        let (_directory, file, size) = open_input(&verified.path)?;
        if !(1..=MAX_BYTES).contains(&size) {
            return Err(size_error());
        }
        // Read through the existing document binding while its directory and file are held.
        let (binding, bytes) = FileBinding::open_existing(verified.path.clone())
            .map_err(|_| io::Error::other("저장된 HWP 또는 HWPX 원본을 확인하세요."))?;
        if binding.history_stamp() != Some(verified.generation.0)
            || DocumentContentFingerprint::of(&bytes) != verified.content
        {
            return Err(source_changed());
        }
        if bytes_format(&bytes) != Some(binding.format()) {
            return Err(io::Error::other("저장된 HWP 또는 HWPX 원본을 확인하세요."));
        }
        Ok(Self(ReviewInput { path: verified.path.clone(), name, bytes, identity: LinkedFileIdentity::read(&file)? }))
    }

    pub fn capture_attachments(&self, paths: Vec<PathBuf>) -> io::Result<BusinessReviewAttachments> {
        if paths.len() > MAX_REVIEW_ATTACHMENTS {
            return Err(io::Error::other("검토 묶음에는 붙임 파일을 20개까지 넣을 수 있습니다."));
        }
        let mut remaining = MAX_BYTES - self.0.bytes.len() as u64;
        let mut names = HashSet::with_capacity(paths.len());
        let mut attachments = Vec::with_capacity(paths.len());
        for path in paths {
            let attachment = ReviewInput::capture(path, remaining)?;
            if !names.insert(attachment.name.to_lowercase()) {
                return Err(io::Error::other("이름이 같은 붙임은 파일명을 구분해 주세요."));
            }
            remaining -= attachment.bytes.len() as u64;
            attachments.push(attachment);
        }
        Ok(BusinessReviewAttachments(attachments))
    }

    pub fn review(self, attachments: BusinessReviewAttachments, memo: &str) -> io::Result<BusinessReviewBundle> {
        let memo = memo.trim();
        if memo.encode_utf16().count() > 1000
            || memo.chars().any(|ch| !matches!(ch, '\n' | '\r' | '\t') && unsafe_review_char(ch))
        {
            return Err(io::Error::other("검토 메모에 표시할 수 없는 문자가 있거나 1,000자를 넘습니다."));
        }
        let payload = self.0.bytes.len() as u64 + attachments.0.iter().map(|file| file.bytes.len() as u64).sum::<u64>();
        if payload > MAX_BYTES {
            return Err(size_error());
        }
        Ok(BusinessReviewBundle { document: self.0, attachments: attachments.0, memo: memo.to_owned() })
    }
}

pub struct BusinessReviewAttachments(Vec<ReviewInput>);

pub struct BusinessReviewBundle {
    document: ReviewInput,
    attachments: Vec<ReviewInput>,
    memo: String,
}

impl BusinessReviewBundle {
    pub fn document_path(&self) -> &Path { &self.document.path }

    pub fn attachment_paths(&self) -> impl Iterator<Item = &Path> {
        self.attachments.iter().map(|file| file.path.as_path())
    }

    pub fn memo(&self) -> &str { &self.memo }

    pub fn approve(self) -> ApprovedBusinessReviewBundle { ApprovedBusinessReviewBundle(self) }

    fn archive(&self) -> io::Result<Vec<u8>> {
        let mut archive = ZipWriter::new(Cursor::new(Vec::new()));
        let document = self.document.append("본문", &mut archive)?;
        let attachments = self.attachments.iter().map(|file| file.append("붙임", &mut archive))
            .collect::<io::Result<_>>()?;
        let manifest = serde_json::to_vec_pretty(&ReviewManifest {
            version: 1, purpose: "review", status: "draft", notes: &self.memo, document, attachments,
        }).map_err(io::Error::other)?;
        archive.start_file(MANIFEST, stored_options()).map_err(io::Error::other)?;
        archive.write_all(&manifest)?;
        archive.write_all(b"\n")?;
        Ok(archive.finish().map_err(io::Error::other)?.into_inner())
    }
}

pub struct ApprovedBusinessReviewBundle(BusinessReviewBundle);

impl ApprovedBusinessReviewBundle {
    pub fn save_new_zip(self, output: &Path) -> io::Result<()> {
        let name = output.file_name().ok_or_else(invalid_name)?;
        archive_name(output)?;
        if !output.extension().is_some_and(|extension| extension.eq_ignore_ascii_case("zip")) {
            return Err(io::Error::other("새 ZIP 파일을 선택하세요."));
        }
        let parent = output.parent().ok_or_else(invalid_name)?;
        let _document = self.0.document.hold_verified()?;
        let _attachments = self.0.attachments.iter().map(ReviewInput::hold_verified).collect::<io::Result<Vec<_>>>()?;
        let directory = CheckedDirectory::open_for_store(parent).map_err(io::Error::other)?;
        let target = directory.canonical_path().map_err(io::Error::other)?.join(name);
        let bytes = self.0.archive()?;
        write_new_output(&target, &bytes).map_err(|error| {
            if error.kind() == io::ErrorKind::AlreadyExists {
                io::Error::new(io::ErrorKind::AlreadyExists, "같은 이름의 ZIP 파일이 있습니다. 새 이름을 선택하세요.")
            } else {
                error
            }
        })
    }
}

#[derive(Serialize)]
struct ReviewManifest<'a> {
    version: u8,
    purpose: &'static str,
    status: &'static str,
    notes: &'a str,
    document: ReviewEntry,
    attachments: Vec<ReviewEntry>,
}

#[derive(Serialize)]
struct ReviewEntry {
    path: String,
    bytes: usize,
    sha256: String,
}

struct ReviewInput {
    path: PathBuf,
    name: String,
    identity: LinkedFileIdentity,
    bytes: Vec<u8>,
}

impl ReviewInput {
    fn capture(path: PathBuf, remaining: u64) -> io::Result<Self> {
        let name = archive_name(&path)?;
        let (_directory, file, size) = open_input(&path)?;
        if size > remaining {
            return Err(size_error());
        }
        let identity = LinkedFileIdentity::read(&file)?;
        let mut bytes = Vec::with_capacity(size as usize);
        file.take(size + 1).read_to_end(&mut bytes)?;
        if bytes.len() as u64 != size {
            return Err(source_changed());
        }
        Ok(Self { path, name, identity, bytes })
    }

    fn hold_verified(&self) -> io::Result<(CheckedDirectory, File)> {
        let (directory, mut file, size) = open_input(&self.path).map_err(|_| source_changed())?;
        if LinkedFileIdentity::read(&file)? != self.identity || size != self.bytes.len() as u64 {
            return Err(source_changed());
        }
        let mut buffer = [0; 8192];
        for expected in self.bytes.chunks(buffer.len()) {
            let observed = &mut buffer[..expected.len()];
            file.read_exact(observed).map_err(|_| source_changed())?;
            if observed != expected {
                return Err(source_changed());
            }
        }
        Ok((directory, file))
    }

    fn append(&self, folder: &str, archive: &mut ZipWriter<Cursor<Vec<u8>>>) -> io::Result<ReviewEntry> {
        let path = format!("{folder}/{}", self.name);
        archive.start_file(&path, stored_options()).map_err(io::Error::other)?;
        archive.write_all(&self.bytes)?;
        Ok(ReviewEntry { path, bytes: self.bytes.len(), sha256: format!("{:x}", Sha256::digest(&self.bytes)) })
    }
}

fn stored_options() -> SimpleFileOptions {
    SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored)
}

fn open_input(path: &Path) -> io::Result<(CheckedDirectory, File, u64)> {
    let parent = path.parent().ok_or_else(invalid_name)?;
    let name = path.file_name().ok_or_else(invalid_name)?;
    // Directory handles deny rename/delete but allow publication in the same folder.
    // The file handle separately denies writes and deletion of the selected input.
    let directory = CheckedDirectory::open_for_store(parent).map_err(io::Error::other)?;
    let (file, metadata) = directory.open_regular_readonly(name).map_err(io::Error::other)?;
    Ok((directory, file, metadata.len()))
}

fn archive_name(path: &Path) -> io::Result<String> {
    let name = path.file_name().and_then(OsStr::to_str).ok_or_else(invalid_name)?;
    if name.starts_with(['.', ' ']) || name.chars().any(unsafe_review_char)
        || name.encode_utf16().count() > 180
    {
        return Err(invalid_name());
    }
    FolderRelativePath::parse(Path::new(name)).map_err(|_| invalid_name())?;
    let name = normalized_name(name)?;
    if name.encode_utf16().count() > 180 {
        return Err(invalid_name());
    }
    Ok(name)
}

fn normalized_name(name: &str) -> io::Result<String> {
    #[link(name = "normaliz")]
    unsafe extern "system" {
        fn NormalizeString(form: i32, source: *const u16, length: i32, target: *mut u16, capacity: i32) -> i32;
    }
    const NFC: i32 = 1;
    let source: Vec<_> = name.encode_utf16().collect();
    let length = source.len() as i32;
    // The first call asks Windows how much space to reserve for this bounded name.
    let capacity = unsafe { NormalizeString(NFC, source.as_ptr(), length, std::ptr::null_mut(), 0) };
    if capacity <= 0 { return Err(invalid_name()); }
    let mut target = vec![0; capacity as usize];
    let written = unsafe { NormalizeString(NFC, source.as_ptr(), length, target.as_mut_ptr(), capacity) };
    if written <= 0 { return Err(invalid_name()); }
    String::from_utf16(&target[..written as usize]).map_err(|_| invalid_name())
}

fn unsafe_review_char(ch: char) -> bool {
    reader::unsafe_manifest_char(ch) || matches!(ch, '\u{2028}' | '\u{2029}' | '\u{2065}')
}

fn invalid_name() -> io::Error { io::Error::other("검토 묶음에 사용할 수 있는 파일 이름을 선택하세요.") }

fn size_error() -> io::Error { io::Error::other("본문과 붙임의 합계는 50MB까지 검토 묶음에 담을 수 있습니다.") }

fn source_changed() -> io::Error { io::Error::other("검토한 본문 또는 붙임 파일이 변경되었습니다. 다시 선택하세요.") }
