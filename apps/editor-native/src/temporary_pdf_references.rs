use super::*;
use crate::pdf_reference::{PdfCitation, PdfReferenceIndex, PopplerPdfExtractor};
use crate::workspaces::{FolderId, FolderRelativePath};

const MAX_PDFS: usize = 64;
const MAX_PDF_TEXT_BYTES: usize = 16 * 1024 * 1024;
const MAX_MIXED_MATCHES: usize = 64;

#[derive(Default)]
pub(super) struct PdfAttachments {
    next: u64,
    documents: BTreeMap<u64, (Source, PdfReferenceIndex, Option<(FolderId, FolderRelativePath)>)>,
}

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub struct MixedReferenceId {
    session: u64,
    kind: AttachmentKind,
}

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
enum AttachmentKind {
    Native(TemporaryReferenceId),
    Pdf(u64),
}

impl From<TemporaryReferenceId> for MixedReferenceId {
    fn from(id: TemporaryReferenceId) -> Self {
        Self { session: id.index, kind: AttachmentKind::Native(id) }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct MixedReferenceCitation {
    id: MixedReferenceId,
    citation: CitationKind,
}

#[derive(Clone, Debug, Eq, PartialEq)]
enum CitationKind {
    Native(Citation),
    Pdf(PdfCitation),
}

impl MixedReferenceCitation {
    pub fn reference(&self) -> MixedReferenceId {
        self.id
    }

    pub fn native(&self) -> Option<&Citation> {
        match &self.citation {
            CitationKind::Native(citation) => Some(citation),
            CitationKind::Pdf(_) => None,
        }
    }

    pub fn pdf(&self) -> Option<&PdfCitation> {
        match &self.citation {
            CitationKind::Pdf(citation) => Some(citation),
            CitationKind::Native(_) => None,
        }
    }
}

pub struct MixedReferenceMatches {
    pub citations: Vec<MixedReferenceCitation>,
    pub has_more: bool,
}

impl TemporaryReferences {
    pub(super) fn pdf_label(&self, id: MixedReferenceId) -> Result<&str, TemporaryReferenceError> {
        let AttachmentKind::Pdf(key) = id.kind else { return Err(unknown_reference()) };
        let (source, _, _) = self.pdfs.documents.get(&key).ok_or_else(stale_citation)?;
        source.path.file_name().and_then(|name| name.to_str())
            .filter(|label| label.len() <= 512 && !label.chars().any(char::is_control))
            .ok_or(TemporaryReferenceError::InvalidPath)
    }

    pub fn attach_pdf(
        &mut self, store: &mut WorkspaceStore, path: &Path, extractor: &PopplerPdfExtractor,
    ) -> Result<MixedReferenceId, TemporaryReferenceError> {
        let session = self.checked_index(store)?.identity();
        if !path.is_absolute() || path.file_name().is_none() {
            return Err(TemporaryReferenceError::InvalidPath);
        }
        let bytes = read_source(path)?;
        self.insert_pdf(session, path, &bytes, extractor, None, None)
    }

    pub fn attach_linked_pdf(
        &mut self, store: &mut WorkspaceStore, folder: FolderId, path: &FolderRelativePath,
        extractor: &PopplerPdfExtractor,
    ) -> Result<MixedReferenceId, TemporaryReferenceError> {
        let session = self.checked_index(store)?.identity();
        let bytes = store.read_linked_document(self.workspace, folder, path)
            .map_err(TemporaryReferenceError::LinkedRead)?;
        self.insert_pdf(session, path.as_path(), &bytes, extractor, Some((folder, path.clone())), None)
    }

    /// Reindexes a changed linked PDF and retires its old attachment ID.
    pub fn refresh_linked_pdf(
        &mut self, store: &mut WorkspaceStore, id: MixedReferenceId, extractor: &PopplerPdfExtractor,
    ) -> Result<MixedReferenceId, TemporaryReferenceError> {
        let index = self.checked_index(store)?;
        check_session(index, id)?;
        let AttachmentKind::Pdf(key) = id.kind else { return Err(unknown_reference()) };
        let (source, _, linked) = self.pdfs.documents.get(&key).ok_or_else(unknown_reference)?;
        let (folder, path) = linked.clone().ok_or(TemporaryReferenceError::InvalidPath)?;
        let bytes = store.read_linked_document(self.workspace, folder, &path)
            .map_err(TemporaryReferenceError::LinkedRead)?;
        match check_fingerprint(source, &bytes) {
            Ok(()) => Ok(id),
            Err(TemporaryReferenceError::SourceChanged) => self.insert_pdf(
                id.session, path.as_path(), &bytes, extractor, Some((folder, path.clone())), Some(key),
            ),
            Err(error) => Err(error),
        }
    }

    fn insert_pdf(
        &mut self, session: u64, path: &Path, bytes: &[u8], extractor: &PopplerPdfExtractor,
        linked: Option<(FolderId, FolderRelativePath)>,
        replacing: Option<u64>,
    ) -> Result<MixedReferenceId, TemporaryReferenceError> {
        if replacing.is_none() && self.pdfs.documents.len() >= MAX_PDFS {
            return Err(TemporaryReferenceError::Pdf(PdfReferenceError::LimitReached));
        }
        let index = extractor.extract(bytes).map_err(TemporaryReferenceError::Pdf)?;
        let text_used: usize = self.pdfs.documents.iter().filter(|(id, _)| Some(**id) != replacing)
            .map(|(_, (_, index, _))| index.text_bytes()).sum();
        if index.text_bytes() > MAX_PDF_TEXT_BYTES - text_used {
            return Err(TemporaryReferenceError::Pdf(PdfReferenceError::LimitReached));
        }
        let id = self.pdfs.next;
        self.pdfs.next = id.checked_add(1).ok_or(TemporaryReferenceError::Pdf(PdfReferenceError::LimitReached))?;
        let source = Source { path: path.to_owned(), fingerprint: Sha256::digest(bytes).into() };
        if let Some(old) = replacing {
            self.pdfs.documents.remove(&old);
        }
        self.pdfs.documents.insert(id, (source, index, linked));
        Ok(MixedReferenceId { session, kind: AttachmentKind::Pdf(id) })
    }

    pub fn mixed_attachments(
        &self, store: &mut WorkspaceStore,
    ) -> Result<Vec<(MixedReferenceId, &Path)>, TemporaryReferenceError> {
        let session = self.checked_index(store)?.identity();
        let mut entries: Vec<_> = self.sources.iter().map(|(&reference, source)| {
            let id = TemporaryReferenceId { index: session, reference };
            (id.into(), source.path.as_path())
        }).collect();
        entries.extend(self.pdfs.documents.iter().map(|(&id, (source, _, _))| {
            (MixedReferenceId { session, kind: AttachmentKind::Pdf(id) }, source.path.as_path())
        }));
        Ok(entries)
    }

    pub fn remove_mixed(
        &mut self, store: &mut WorkspaceStore, id: MixedReferenceId,
    ) -> Result<(), TemporaryReferenceError> {
        let index = self.checked_index(store)?;
        check_session(index, id)?;
        match id.kind {
            AttachmentKind::Native(id) => self.remove(store, id),
            AttachmentKind::Pdf(id) => self.pdfs.documents.remove(&id).map(|_| ()).ok_or_else(unknown_reference),
        }
    }

    pub fn find_mixed(
        &self, store: &mut WorkspaceStore, selected: &[MixedReferenceId], query: &str,
    ) -> Result<MixedReferenceMatches, TemporaryReferenceError> {
        let index = self.checked_index(store)?;
        if query.trim().is_empty() {
            return Err(TemporaryReferenceError::Index(ReferenceError::InvalidQuery));
        }
        let mut seen = std::collections::HashSet::new();
        let mut citations = Vec::new();
        let mut has_more = false;
        for id in selected.iter().copied().filter(|id| seen.insert(*id)) {
            check_session(index, id)?;
            let (matches, overflow) = match id.kind {
                AttachmentKind::Native(id) => {
                    self.verified_bytes(id.reference)?;
                    let matches = index.find(self.workspace, &[id.reference], query)
                        .map_err(TemporaryReferenceError::Index)?;
                    (matches.citations.into_iter().map(CitationKind::Native).collect::<Vec<_>>(), matches.has_more)
                }
                AttachmentKind::Pdf(key) => {
                    let (source, pdf, linked) = self.pdfs.documents.get(&key).ok_or_else(unknown_reference)?;
                    self.verified_pdf(store, source, linked.as_ref())?;
                    let matches = pdf.find(query).map_err(TemporaryReferenceError::Pdf)?;
                    (matches.citations.into_iter().map(CitationKind::Pdf).collect(), matches.has_more)
                }
            };
            let remaining = MAX_MIXED_MATCHES - citations.len();
            has_more |= overflow || matches.len() > remaining;
            citations.extend(matches.into_iter().take(remaining).map(|citation| MixedReferenceCitation { id, citation }));
        }
        Ok(MixedReferenceMatches { citations, has_more })
    }

    /// Resolve to the exact excerpt only after checking the active chat and current file bytes.
    pub fn read_mixed(
        &self, store: &mut WorkspaceStore, hit: &MixedReferenceCitation,
    ) -> Result<&str, TemporaryReferenceError> {
        let index = self.checked_index(store)?;
        check_session(index, hit.id)?;
        match (&hit.id.kind, &hit.citation) {
            (AttachmentKind::Native(id), CitationKind::Native(citation)) => {
                let (_, excerpt) = index.read(self.workspace, citation).map_err(TemporaryReferenceError::Index)?;
                self.verified_bytes(id.reference)?;
                Ok(excerpt)
            }
            (AttachmentKind::Pdf(id), CitationKind::Pdf(citation)) => {
                let (source, pdf, linked) = self.pdfs.documents.get(id).ok_or_else(stale_citation)?;
                let bytes = self.verified_pdf(store, source, linked.as_ref())?;
                pdf.read(&bytes, citation).map_err(TemporaryReferenceError::Pdf)
            }
            _ => Err(stale_citation()),
        }
    }

    pub fn load_mixed_source(
        &self, store: &mut WorkspaceStore, hit: &MixedReferenceCitation,
    ) -> Result<Vec<u8>, TemporaryReferenceError> {
        let index = self.checked_index(store)?;
        check_session(index, hit.id)?;
        match (&hit.id.kind, &hit.citation) {
            (AttachmentKind::Native(_), CitationKind::Native(citation)) => self.load_citation(store, citation),
            (AttachmentKind::Pdf(id), CitationKind::Pdf(citation)) => {
                let (source, pdf, linked) = self.pdfs.documents.get(id).ok_or_else(stale_citation)?;
                let bytes = self.verified_pdf(store, source, linked.as_ref())?;
                pdf.read(&bytes, citation).map_err(TemporaryReferenceError::Pdf)?;
                Ok(bytes)
            }
            _ => Err(stale_citation()),
        }
    }

    fn verified_pdf(
        &self, store: &WorkspaceStore, source: &Source, linked: Option<&(FolderId, FolderRelativePath)>,
    ) -> Result<Vec<u8>, TemporaryReferenceError> {
        let Some((folder, path)) = linked else { return verified_source(source) };
        let bytes = store.read_linked_document(self.workspace, *folder, path)
            .map_err(TemporaryReferenceError::LinkedRead)?;
        check_fingerprint(source, &bytes)?;
        Ok(bytes)
    }
}

fn check_session(index: &ReferenceIndex, id: MixedReferenceId) -> Result<(), TemporaryReferenceError> {
    if index.identity() != id.session {
        return Err(unknown_reference());
    }
    Ok(())
}

fn unknown_reference() -> TemporaryReferenceError {
    TemporaryReferenceError::Index(ReferenceError::UnknownReference)
}

fn stale_citation() -> TemporaryReferenceError {
    TemporaryReferenceError::Index(ReferenceError::StaleCitation)
}
