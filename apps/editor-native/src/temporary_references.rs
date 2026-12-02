use std::{
    collections::{BTreeMap, BTreeSet},
    fmt,
    fs::File,
    io::{self, Read},
    path::{Path, PathBuf},
};

use sha2::{Digest, Sha256};
use crate::pdf_reference::PdfReferenceError;

#[path = "temporary_pdf_references.rs"]
mod pdf;
pub use pdf::{MixedReferenceCitation, MixedReferenceId, MixedReferenceMatches, RegisteredPdfOcr};
#[path = "temporary_pdf_approval.rs"]
mod pdf_approval;
pub use pdf_approval::{ApprovedPdfReferences, PdfReferenceExcerpt, PdfReferenceReview};
pub(crate) use pdf_approval::ValidatedPdfReferences;
#[path = "temporary_word_reference.rs"]
mod word;
pub use word::{ApprovedWordReference, WordCitation, WordReference, WordReferenceExcerpt, WordReferenceReview, extract_docx_paragraphs};
pub(crate) use word::{extract_paragraphs, with_docx_body};
pub(crate) use word::ValidatedWordReference;
#[path = "temporary_excel_reference.rs"]
mod excel;
pub use excel::{ApprovedExcelReference, ExcelCitation, ExcelOriginal, ExcelReference, ExcelReferenceReview};
pub(crate) use excel::ValidatedExcelReference;

use crate::{
    model_runtime::ModelSelection,
    open,
    reference_index::{Citation, ReferenceError, ReferenceId, ReferenceIndex, ReferenceMatches},
    reference_transfer::{
        ApprovedReferenceTransfer, ReferenceTransferData, ReferenceTransferError,
        ReferenceTransferReview,
    },
    workspaces::{ThreadId, WorkspaceId, WorkspaceStore, WorkspaceStoreError},
};

const MAX_SOURCE_BYTES: u64 = 32 * 1024 * 1024;

#[derive(Debug)]
pub enum TemporaryReferenceError {
    NoActiveChat,
    WrongChat,
    Closed,
    InvalidPath,
    SourceChanged,
    SourceTooLarge,
    InvalidText,
    Pdf(PdfReferenceError),
    InvalidWordDocument,
    InvalidExcelDocument,
    UnknownExcelSheet,
    InvalidExcelCell,
    Read(io::Error),
    LinkedRead(crate::workspaces::LinkedFolderError),
    Workspace(WorkspaceStoreError),
    Index(ReferenceError),
    Transfer(ReferenceTransferError),
}

impl fmt::Display for TemporaryReferenceError {
    fn fmt(&self, output: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoActiveChat => output.write_str("참고 자료를 첨부할 채팅을 선택하세요."),
            Self::WrongChat => output.write_str("참고 자료를 첨부한 채팅으로 돌아가세요."),
            Self::Closed => output.write_str("임시 참고 자료 세션이 종료되었습니다."),
            Self::InvalidPath => output.write_str("첨부할 파일 경로를 확인하세요."),
            Self::SourceChanged => output.write_str("참고 자료가 바뀌었습니다. 파일을 다시 첨부하세요."),
            Self::SourceTooLarge => output.write_str("참고 자료가 32 MiB를 초과합니다."),
            Self::InvalidText => output.write_str("UTF-8 TXT 또는 Markdown 참고 파일을 선택하세요."),
            Self::Pdf(error) => write!(output, "{error}"),
            Self::InvalidWordDocument => output.write_str("Word 문서의 본문을 읽을 수 없습니다."),
            Self::InvalidExcelDocument => output.write_str("Excel 통합 문서의 시트 또는 셀 데이터를 읽을 수 없습니다."),
            Self::UnknownExcelSheet => output.write_str("선택한 Excel 시트를 찾을 수 없습니다."),
            Self::InvalidExcelCell => output.write_str("Excel 셀의 A1 주소를 확인하세요."),
            Self::Read(error) => write!(output, "참고 자료를 읽을 수 없습니다. {error}"),
            Self::LinkedRead(error) => write!(output, "{error}"),
            Self::Workspace(error) => write!(output, "{error}"),
            Self::Index(error) => write!(output, "{error}"),
            Self::Transfer(error) => write!(output, "{error}"),
        }
    }
}

impl std::error::Error for TemporaryReferenceError {}

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub struct TemporaryReferenceId {
    index: u64,
    reference: ReferenceId,
}

impl TemporaryReferenceId {
    /// The attachment a [`Citation`] of this session points at, compared with [`Citation::reference`].
    pub fn reference(&self) -> ReferenceId {
        self.reference
    }
}

pub struct TemporaryReferences {
    profile: PathBuf,
    workspace: WorkspaceId,
    thread: ThreadId,
    index: Option<ReferenceIndex>,
    sources: BTreeMap<ReferenceId, Source>,
    pdfs: pdf::PdfAttachments,
}

struct Source {
    path: PathBuf,
    fingerprint: [u8; 32],
}

pub struct TemporaryReferenceReview {
    review: ReferenceTransferReview,
    citations: Vec<Citation>,
}

impl TemporaryReferenceReview {
    pub fn review(&self) -> &ReferenceTransferReview {
        &self.review
    }

    /// Call after explicit approval of the displayed excerpts and destination.
    pub fn approve(self) -> ApprovedTemporaryReferences {
        ApprovedTemporaryReferences {
            review: self.review.approve(),
            citations: self.citations,
        }
    }
}

pub struct ApprovedTemporaryReferences {
    review: ApprovedReferenceTransfer,
    citations: Vec<Citation>,
}

impl TemporaryReferences {
    pub fn new(store: &mut WorkspaceStore) -> Result<Self, TemporaryReferenceError> {
        let (workspace, thread) = active_chat(store)?.ok_or(TemporaryReferenceError::NoActiveChat)?;
        Ok(Self {
            profile: store.directory().to_owned(),
            workspace,
            thread,
            index: Some(ReferenceIndex::new(workspace).map_err(TemporaryReferenceError::Index)?),
            sources: BTreeMap::new(),
            pdfs: pdf::PdfAttachments::default(),
        })
    }

    pub fn attachments(
        &self, store: &mut WorkspaceStore,
    ) -> Result<Vec<(TemporaryReferenceId, &Path)>, TemporaryReferenceError> {
        let index = self.checked_index(store)?.identity();
        Ok(self.sources.iter().map(|(&reference, source)| {
            (TemporaryReferenceId { index, reference }, source.path.as_path())
        }).collect())
    }

    /// Attach a file explicitly selected by the user for this chat.
    pub fn attach(
        &mut self, store: &mut WorkspaceStore, path: &Path,
    ) -> Result<TemporaryReferenceId, TemporaryReferenceError> {
        self.check_chat(store)?;
        let label = path.file_name().and_then(|name| name.to_str())
            .filter(|_| path.is_absolute()).ok_or(TemporaryReferenceError::InvalidPath)?;
        let bytes = read_source(path)?;
        let index = self.index.as_mut().ok_or(TemporaryReferenceError::Closed)?;
        let id = if path.extension().is_some_and(|ext| ext.eq_ignore_ascii_case("txt") || ext.eq_ignore_ascii_case("md")) {
            let text = std::str::from_utf8(&bytes).ok().filter(|text| !text.contains('\0'))
                .ok_or(TemporaryReferenceError::InvalidText)?;
            let text = text.strip_prefix('\u{feff}').unwrap_or(text);
            index.attach_text(self.workspace, label.to_owned(), text)
        } else {
            let mut editor = open();
            let version = editor.open_document(&bytes)
                .map_err(|error| TemporaryReferenceError::Index(ReferenceError::Document(error)))?;
            index.attach(self.workspace, label.to_owned(), &editor, version)
        }.map_err(TemporaryReferenceError::Index)?;
        self.sources.insert(id, Source { path: path.to_owned(), fingerprint: Sha256::digest(bytes).into() });
        Ok(TemporaryReferenceId { index: index.identity(), reference: id })
    }

    pub fn remove(
        &mut self, store: &mut WorkspaceStore, id: TemporaryReferenceId,
    ) -> Result<(), TemporaryReferenceError> {
        self.check_chat(store)?;
        let index = self.index.as_mut().ok_or(TemporaryReferenceError::Closed)?;
        let reference = checked_reference(index, id)?;
        index.remove(self.workspace, reference).map_err(TemporaryReferenceError::Index)?;
        self.sources.remove(&reference);
        Ok(())
    }

    /// Drop all indexed contents and invalidate outstanding citations and approvals.
    pub fn close(&mut self) {
        self.index = None;
        self.sources.clear();
        self.pdfs = pdf::PdfAttachments::default();
    }

    pub fn find(
        &self, store: &mut WorkspaceStore, selected: &[TemporaryReferenceId], query: &str,
    ) -> Result<ReferenceMatches, TemporaryReferenceError> {
        self.search_selected(store, selected, |index, workspace, selected|
            index.find(workspace, selected, query))
    }

    pub fn find_question(
        &self, store: &mut WorkspaceStore, selected: &[TemporaryReferenceId], question: &str,
    ) -> Result<ReferenceMatches, TemporaryReferenceError> {
        self.search_selected(store, selected, |index, workspace, selected|
            index.find_question(workspace, selected, question))
    }

    /// N036: BM25 or hybrid passage ranking over the selected attachments, cited like
    /// [`Self::find_question`]. `Ok(None)` when the embedding model of a hybrid ranking could not run.
    pub fn find_ranked(
        &self, store: &mut WorkspaceStore, selected: &[TemporaryReferenceId], query: &str,
        ranking: crate::reference_ranking::Ranking<'_>,
    ) -> Result<Option<ReferenceMatches>, TemporaryReferenceError> {
        let mut ranked = true;
        let matches = self.search_selected(store, selected, |index, workspace, selected| {
            Ok(index.find_ranked(workspace, selected, query, ranking)?.unwrap_or_else(|| {
                ranked = false;
                ReferenceMatches { citations: Vec::new(), has_more: false }
            }))
        })?;
        Ok(ranked.then_some(matches))
    }

    fn search_selected(
        &self, store: &mut WorkspaceStore, selected: &[TemporaryReferenceId],
        search: impl FnOnce(&ReferenceIndex, WorkspaceId, &[ReferenceId]) -> Result<ReferenceMatches, ReferenceError>,
    ) -> Result<ReferenceMatches, TemporaryReferenceError> {
        let index = self.checked_index(store)?;
        let selected = selected.iter().map(|id| checked_reference(index, *id))
            .collect::<Result<Vec<_>, _>>()?;
        let matches = search(index, self.workspace, &selected).map_err(TemporaryReferenceError::Index)?;
        self.verify_sources(selected.into_iter())?;
        Ok(matches)
    }

    pub fn load_citation(
        &self, store: &mut WorkspaceStore, citation: &Citation,
    ) -> Result<Vec<u8>, TemporaryReferenceError> {
        self.checked_index(store)?.read(self.workspace, citation)
            .map_err(TemporaryReferenceError::Index)?;
        self.verified_bytes(citation.reference())
    }

    pub fn read_citation(
        &self, store: &mut WorkspaceStore, citation: &Citation,
    ) -> Result<(&str, &str), TemporaryReferenceError> {
        let (label, excerpt) = self.checked_index(store)?.read(self.workspace, citation)
            .map_err(TemporaryReferenceError::Index)?;
        self.verified_bytes(citation.reference())?;
        Ok((label, excerpt))
    }

    /// Returns only the current citation's body paragraph, cell paragraph, or text line for local display.
    pub fn read_original_location(
        &self, store: &mut WorkspaceStore, citation: &Citation,
    ) -> Result<&str, TemporaryReferenceError> {
        let text = self.checked_index(store)?.read_original_location(self.workspace, citation)
            .map_err(TemporaryReferenceError::Index)?;
        self.verified_bytes(citation.reference())?;
        Ok(text)
    }

    pub fn capture_review(
        &self, store: &mut WorkspaceStore, model: &ModelSelection, selected: &[Citation],
    ) -> Result<TemporaryReferenceReview, TemporaryReferenceError> {
        let index = self.checked_index(store)?;
        let review = ReferenceTransferReview::capture(index, self.workspace, model, selected)
            .map_err(TemporaryReferenceError::Transfer)?;
        self.verify_sources(selected.iter().map(Citation::reference))?;
        Ok(TemporaryReferenceReview { review, citations: selected.to_vec() })
    }

    pub fn consume_approval<'a>(
        &'a self, store: &mut WorkspaceStore, model: &'a ModelSelection,
        approved: ApprovedTemporaryReferences,
    ) -> Result<ReferenceTransferData<'a>, TemporaryReferenceError> {
        let index = self.checked_index(store)?;
        let data = approved.review.into_data(index, Some(self.workspace), model)
            .map_err(TemporaryReferenceError::Transfer)?;
        self.verify_sources(approved.citations.iter().map(Citation::reference))?;
        Ok(data)
    }

    fn check_chat(&self, store: &mut WorkspaceStore) -> Result<(), TemporaryReferenceError> {
        if self.index.is_none() {
            return Err(TemporaryReferenceError::Closed);
        }
        if store.directory() != self.profile || active_chat(store)? != Some((self.workspace, self.thread)) {
            return Err(TemporaryReferenceError::WrongChat);
        }
        Ok(())
    }

    fn checked_index(&self, store: &mut WorkspaceStore) -> Result<&ReferenceIndex, TemporaryReferenceError> {
        self.check_chat(store)?;
        self.index.as_ref().ok_or(TemporaryReferenceError::Closed)
    }

    fn checked_approval_index(
        &self, store: &mut WorkspaceStore, revision: u64,
    ) -> Result<&ReferenceIndex, TemporaryReferenceError> {
        let index = self.checked_index(store)?;
        if store.state().revision() != revision {
            return Err(TemporaryReferenceError::WrongChat);
        }
        Ok(index)
    }

    fn verify_sources(&self, selected: impl Iterator<Item = ReferenceId>) -> Result<(), TemporaryReferenceError> {
        for id in selected.collect::<BTreeSet<_>>() {
            self.verified_bytes(id)?;
        }
        Ok(())
    }

    fn verified_bytes(&self, id: ReferenceId) -> Result<Vec<u8>, TemporaryReferenceError> {
        let source = self.sources.get(&id)
            .ok_or(TemporaryReferenceError::Index(ReferenceError::UnknownReference))?;
        verified_source(source)
    }
}

fn checked_reference(index: &ReferenceIndex, id: TemporaryReferenceId) -> Result<ReferenceId, TemporaryReferenceError> {
    if id.index != index.identity() {
        return Err(TemporaryReferenceError::Index(ReferenceError::UnknownReference));
    }
    Ok(id.reference)
}

fn active_chat(store: &mut WorkspaceStore) -> Result<Option<(WorkspaceId, ThreadId)>, TemporaryReferenceError> {
    store.refresh().map_err(TemporaryReferenceError::Workspace)?;
    let state = store.state();
    Ok(state.active_workspace().and_then(|id| {
        state.workspace(id).map(|workspace| (id, workspace.active_thread()))
    }))
}

fn read_source(path: &Path) -> Result<Vec<u8>, TemporaryReferenceError> {
    let file = File::open(path).map_err(TemporaryReferenceError::Read)?;
    if !file.metadata().map_err(TemporaryReferenceError::Read)?.is_file() {
        return Err(TemporaryReferenceError::InvalidPath);
    }
    let mut bytes = Vec::new();
    file.take(MAX_SOURCE_BYTES + 1).read_to_end(&mut bytes).map_err(TemporaryReferenceError::Read)?;
    if bytes.len() as u64 > MAX_SOURCE_BYTES {
        return Err(TemporaryReferenceError::SourceTooLarge);
    }
    Ok(bytes)
}

fn verified_source(source: &Source) -> Result<Vec<u8>, TemporaryReferenceError> {
    let bytes = read_source(&source.path)?;
    check_fingerprint(source, &bytes)?;
    Ok(bytes)
}

fn check_fingerprint(source: &Source, bytes: &[u8]) -> Result<(), TemporaryReferenceError> {
    let fingerprint: [u8; 32] = Sha256::digest(bytes).into();
    if fingerprint != source.fingerprint {
        return Err(TemporaryReferenceError::SourceChanged);
    }
    Ok(())
}

#[cfg(test)]
#[path = "temporary_references_tests.rs"]
mod tests;
