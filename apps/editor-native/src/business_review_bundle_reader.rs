use std::{collections::HashSet, io::{self, Cursor, Read}, path::{Path, PathBuf}};

use serde::Deserialize;
use sha2::{Digest, Sha256};
use zip::ZipArchive;

use super::{MANIFEST, MAX_BYTES, MAX_REVIEW_ATTACHMENTS, ReviewInput, bytes_format, normalized_name, write_new_output};
use crate::{DocumentFormat, workspaces::{CheckedDirectory, FolderRelativePath, LinkedFolderError}};

const MAX_ARCHIVE_BYTES: u64 = MAX_BYTES + 128_000;
const MAX_MANIFEST_BYTES: u64 = 64_000;

pub struct VerifiedBusinessReviewBundle {
    source: ReviewInput,
    manifest: Manifest,
    document: Vec<u8>,
    format: DocumentFormat,
}

impl VerifiedBusinessReviewBundle {
    pub fn open(path: PathBuf) -> io::Result<Self> {
        if !path.extension().is_some_and(|ext| ext.eq_ignore_ascii_case("zip")) {
            return Err(invalid_archive());
        }
        let source = ReviewInput::capture(path, MAX_ARCHIVE_BYTES)?;
        if let Some(stored_digest) = digest_in_name(&source.name)
            && !stored_digest.eq_ignore_ascii_case(&format!("{:x}", Sha256::digest(&source.bytes)))
        {
            return Err(io::Error::other("보관 파일명의 SHA-256과 검토 묶음이 다릅니다."));
        }
        let (manifest, document, format) = verify(&source.bytes)?;
        Ok(Self { source, manifest, document, format })
    }

    pub fn document_name(&self) -> &str { self.manifest.document.name() }

    pub fn attachment_names(&self) -> impl Iterator<Item = &str> {
        self.manifest.attachments.iter().map(Member::name)
    }

    /// Identifies the archive members eligible for native document review.
    pub fn attachment_documents(&self) -> impl Iterator<Item = (usize, &str)> {
        self.manifest.attachments.iter().enumerate().filter_map(|(index, member)| {
            (member.bytes != 0 && document_format(member.name()).is_ok()).then_some((index, member.name()))
        })
    }

    pub fn memo(&self) -> &str { &self.manifest.notes }

    /// Recheck and hold the selected archive through opening the detached body.
    pub fn open_body<T>(self, open: impl FnOnce(&[u8], DocumentFormat) -> T) -> io::Result<T> {
        let _source = self.hold_source()?;
        Ok(open(&self.document, self.format))
    }

    /// Holds the verified archive while streaming one explicitly selected HWP/HWPX member.
    pub fn open_attachment<T>(self, index: usize, open: impl FnOnce(&[u8], DocumentFormat) -> T) -> io::Result<T> {
        let member = self.manifest.attachments.get(index).filter(|member| member.bytes != 0)
            .ok_or_else(|| io::Error::other("열 문서 붙임을 다시 선택하세요."))?;
        let format = document_format(member.name())
            .map_err(|_| io::Error::other("HWP 또는 HWPX 문서 붙임만 열 수 있습니다."))?;
        let _source = self.hold_source()?;
        let mut archive = ZipArchive::new(Cursor::new(self.source.bytes.as_slice())).map_err(|_| invalid_archive())?;
        let mut bytes = Vec::with_capacity(member.bytes as usize);
        verify_member(&mut archive, member, Some(&mut bytes))?;
        if bytes_format(&bytes) != Some(format) {
            return Err(io::Error::other("붙임의 확장자와 문서 형식이 일치하지 않습니다."));
        }
        Ok(open(&bytes, format))
    }

    fn hold_source(&self) -> io::Result<(CheckedDirectory, std::fs::File)> {
        self.source.hold_verified()
            .map_err(|_| io::Error::other("검토 묶음 파일이 변경되었습니다. 다시 선택하세요."))
    }

    pub fn prepare_archive(self, folder: &Path) -> io::Result<BusinessReviewArchive> {
        let directory = CheckedDirectory::open_for_store(folder).map_err(io::Error::other)?;
        let path = directory.canonical_path().map_err(io::Error::other)?;
        let name = format!("검토-{:x}.zip", Sha256::digest(&self.source.bytes));
        Ok(BusinessReviewArchive { source: self.source, directory, target: path.join(name) })
    }
}

pub struct BusinessReviewArchive {
    source: ReviewInput,
    directory: CheckedDirectory,
    target: PathBuf,
}

impl BusinessReviewArchive {
    pub fn source_path(&self) -> &Path { &self.source.path }

    pub fn target_path(&self) -> &Path { &self.target }

    pub fn approve(self) -> ApprovedBusinessReviewArchive { ApprovedBusinessReviewArchive(self) }

    fn same_existing_file(&self) -> io::Result<bool> {
        let name = self.target.file_name().ok_or_else(invalid_archive)?;
        let (mut file, metadata) = match self.directory.open_regular_readonly(name) {
            Ok(input) => input,
            Err(LinkedFolderError::Io(error)) if error.kind() == io::ErrorKind::NotFound => return Ok(false),
            Err(error) => return Err(io::Error::other(error)),
        };
        let different = || io::Error::new(io::ErrorKind::AlreadyExists,
            "보관 폴더의 같은 이름 파일과 검토 묶음이 다릅니다.");
        if metadata.len() != self.source.bytes.len() as u64 {
            return Err(different());
        }
        let mut buffer = [0; 8192];
        for expected in self.source.bytes.chunks(buffer.len()) {
            let observed = &mut buffer[..expected.len()];
            file.read_exact(observed)?;
            if observed != expected {
                return Err(different());
            }
        }
        Ok(true)
    }
}

pub struct ApprovedBusinessReviewArchive(BusinessReviewArchive);

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ReviewArchiveOutcome {
    Created,
    Existing,
}

impl ApprovedBusinessReviewArchive {
    pub fn store(self) -> io::Result<ReviewArchiveOutcome> {
        let archive = self.0;
        let _source = archive.source.hold_verified()
            .map_err(|_| io::Error::other("검토 묶음 파일이 변경되었습니다. 다시 선택하세요."))?;
        if archive.same_existing_file()? {
            return Ok(ReviewArchiveOutcome::Existing);
        }
        match write_new_output(&archive.target, &archive.source.bytes) {
            Ok(()) => Ok(ReviewArchiveOutcome::Created),
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists && archive.same_existing_file()? =>
                Ok(ReviewArchiveOutcome::Existing),
            Err(error) => Err(error),
        }
    }
}

#[derive(Deserialize)]
struct Manifest {
    version: u8,
    purpose: String,
    status: String,
    notes: String,
    document: Member,
    attachments: Vec<Member>,
}

#[derive(Deserialize)]
struct Member {
    path: String,
    bytes: u64,
    sha256: String,
}

impl Member {
    fn name(&self) -> &str { self.path.split_once('/').map_or("", |(_, name)| name) }

    fn validate(&self, folder: &str) -> io::Result<()> {
        if member_folder(&self.path)? != folder || !is_digest(&self.sha256)
            || !self.sha256.bytes().all(|byte| !byte.is_ascii_uppercase())
        {
            return Err(invalid_archive());
        }
        Ok(())
    }
}

fn verify(bytes: &[u8]) -> io::Result<(Manifest, Vec<u8>, DocumentFormat)> {
    let (central_offset, count) = checked_central_directory(bytes)?;
    let mut archive = ZipArchive::new(Cursor::new(bytes)).map_err(|_| invalid_archive())?;
    if archive.len() != count || archive.central_directory_start() != central_offset as u64 {
        return Err(invalid_archive());
    }
    let mut names = HashSet::new();
    for index in 0..count {
        let file = archive.by_index_raw(index).map_err(|_| invalid_archive())?;
        let name = file.name();
        if !file.is_file() || file.is_symlink() || !names.insert(name.to_lowercase())
            || std::str::from_utf8(file.name_raw()).ok() != Some(name)
        {
            return Err(invalid_archive());
        }
        if name != MANIFEST { member_folder(name)?; }
    }

    let record = archive.by_name(MANIFEST).map_err(|_| invalid_archive())?;
    let record_size = record.size();
    if record_size > MAX_MANIFEST_BYTES {
        return Err(invalid_archive());
    }
    let mut record_bytes = Vec::new();
    record.take(MAX_MANIFEST_BYTES + 1).read_to_end(&mut record_bytes).map_err(|_| invalid_archive())?;
    if record_bytes.len() as u64 != record_size {
        return Err(invalid_archive());
    }
    let manifest: Manifest = serde_json::from_slice(&record_bytes).map_err(|_| invalid_archive())?;
    let mut budget = manifest.document.bytes;
    for attachment in &manifest.attachments {
        budget = budget.checked_add(attachment.bytes).ok_or_else(invalid_archive)?;
        attachment.validate("붙임")?;
    }
    if manifest.version != 1 || manifest.purpose != "review" || manifest.status != "draft"
        || manifest.notes.encode_utf16().count() > 1000
        || manifest.notes.chars().any(|ch| !matches!(ch, '\n' | '\r' | '\t') && unsafe_manifest_char(ch))
        || manifest.document.bytes == 0 || budget > MAX_BYTES
        || manifest.attachments.len() > MAX_REVIEW_ATTACHMENTS || manifest.attachments.len() + 2 != count
    {
        return Err(invalid_archive());
    }
    manifest.document.validate("본문")?;
    let format = document_format(manifest.document.name())?;
    let members = std::iter::once(&manifest.document).chain(&manifest.attachments);
    let mut recorded = HashSet::new();
    for member in members {
        if !recorded.insert(member.path.to_lowercase()) {
            return Err(invalid_archive());
        }
    }

    let mut document = Vec::with_capacity(manifest.document.bytes as usize);
    verify_member(&mut archive, &manifest.document, Some(&mut document))?;
    if bytes_format(&document) != Some(format) {
        return Err(invalid_archive());
    }
    for attachment in &manifest.attachments {
        verify_member(&mut archive, attachment, None)?;
    }
    Ok((manifest, document, format))
}

fn verify_member(
    archive: &mut ZipArchive<Cursor<&[u8]>>, expected: &Member, mut body: Option<&mut Vec<u8>>,
) -> io::Result<()> {
    let file = archive.by_name(&expected.path).map_err(|_| invalid_archive())?;
    if file.size() != expected.bytes {
        return Err(invalid_archive());
    }
    let mut reader = file.take(expected.bytes + 1);
    let mut hasher = Sha256::new();
    let mut buffer = [0; 8192];
    let mut total = 0;
    loop {
        let size = reader.read(&mut buffer).map_err(|_| invalid_archive())?;
        if size == 0 { break; }
        let chunk = &buffer[..size];
        total += size as u64;
        hasher.update(chunk);
        if let Some(body) = body.as_mut() { body.extend_from_slice(chunk); }
    }
    if total != expected.bytes || format!("{:x}", hasher.finalize()) != expected.sha256 {
        return Err(io::Error::other(format!("검토 기록과 파일이 일치하지 않습니다. {}", expected.name())));
    }
    Ok(())
}

fn member_folder(path: &str) -> io::Result<&str> {
    let (folder, name) = path.split_once('/').ok_or_else(invalid_archive)?;
    if !matches!(folder, "본문" | "붙임") || name.contains(['/', '\\'])
        || name.is_empty() || name.starts_with(['.', ' ']) || name.encode_utf16().count() > 180
        || name.chars().any(unsafe_manifest_char)
        || normalized_name(name)? != name
    {
        return Err(invalid_archive());
    }
    FolderRelativePath::parse(Path::new(name)).map_err(|_| invalid_archive())?;
    Ok(folder)
}

fn document_format(name: &str) -> io::Result<DocumentFormat> {
    match Path::new(name).extension().and_then(|ext| ext.to_str()) {
        Some(ext) if ext.eq_ignore_ascii_case("hwp") => Ok(DocumentFormat::Hwp),
        Some(ext) if ext.eq_ignore_ascii_case("hwpx") => Ok(DocumentFormat::Hwpx),
        _ => Err(invalid_archive()),
    }
}

fn is_digest(value: &str) -> bool {
    value.len() == 64 && value.bytes().all(|byte| byte.is_ascii_hexdigit())
}

fn digest_in_name(name: &str) -> Option<&str> {
    let (stem, extension) = name.rsplit_once('.')?;
    extension.eq_ignore_ascii_case("zip").then_some(())?;
    stem.strip_prefix("검토-").filter(|value| is_digest(value))
}

fn zip16(block: &[u8], offset: usize) -> usize {
    u16::from_le_bytes([block[offset], block[offset + 1]]) as usize
}

fn zip32(block: &[u8], offset: usize) -> usize {
    u32::from_le_bytes([block[offset], block[offset + 1], block[offset + 2], block[offset + 3]]) as usize
}

// The reader library indexes central entries by raw name and keeps only the last
// identical name. Count actual ZIP32 records before allowing that decoding step.
fn checked_central_directory(bytes: &[u8]) -> io::Result<(usize, usize)> {
    const END_LENGTH: usize = 22;
    const ENTRY_LENGTH: usize = 46;
    let last = bytes.len().checked_sub(END_LENGTH).ok_or_else(invalid_archive)?;
    let first = last.saturating_sub(u16::MAX as usize);
    let end = (first..=last).rev().find(|&index| {
        let end = &bytes[index..];
        end.starts_with(b"PK\x05\x06") && END_LENGTH + zip16(end, 20) == end.len()
    }).ok_or_else(invalid_archive)?;
    let trailer = &bytes[end..];
    let count = zip16(trailer, 10);
    let start = zip32(trailer, 16);
    if zip16(trailer, 4) != 0 || zip16(trailer, 6) != 0 || zip16(trailer, 8) != count
        || !(2..=MAX_REVIEW_ATTACHMENTS + 2).contains(&count)
        || start.checked_add(zip32(trailer, 12)) != Some(end)
    {
        return Err(invalid_archive());
    }
    let mut cursor = start;
    for _ in 0..count {
        let Some(header) = bytes[..end].get(cursor..cursor + ENTRY_LENGTH) else { return Err(invalid_archive()) };
        if !header.starts_with(b"PK\x01\x02") || zip16(header, 34) != 0 {
            return Err(invalid_archive());
        }
        cursor += ENTRY_LENGTH + zip16(header, 28) + zip16(header, 30) + zip16(header, 32);
    }
    if cursor != end {
        return Err(invalid_archive());
    }
    Ok((start, count))
}

// Legacy v1 rejects Unicode control and format characters (Cc and Cf).
pub(super) fn unsafe_manifest_char(ch: char) -> bool {
    ch.is_control() || matches!(ch,
        '\u{00ad}' | '\u{0600}'..='\u{0605}' | '\u{061c}' | '\u{06dd}' | '\u{070f}'
        | '\u{0890}'..='\u{0891}' | '\u{08e2}' | '\u{180e}' | '\u{200b}'..='\u{200f}'
        | '\u{202a}'..='\u{202e}' | '\u{2060}'..='\u{2064}' | '\u{2066}'..='\u{206f}'
        | '\u{feff}' | '\u{fff9}'..='\u{fffb}' | '\u{110bd}' | '\u{110cd}' | '\u{13430}'..='\u{1343f}'
        | '\u{1bca0}'..='\u{1bca3}' | '\u{1d173}'..='\u{1d17a}' | '\u{e0001}' | '\u{e0020}'..='\u{e007f}')
}

fn invalid_archive() -> io::Error { io::Error::other("검토 묶음의 초안 기록, 파일 목록과 용량이 일치하는지 확인하세요.") }
