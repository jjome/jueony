use super::*;
use jueony_editor_native::{
    reference_transfer::ReferenceTransferError,
    temporary_references::{MixedReferenceId, WordCitation, WordReference},
};

const MAX_SOURCES: usize = 64;
const MAX_OFFICE_TEXT_BYTES: usize = 16 * 1024 * 1024;
const MAX_MATCHES: usize = 64;

enum Document {
    Pdf(MixedReferenceId),
    Word(WordReference),
    Excel(ExcelReference),
}

#[derive(Clone, PartialEq)]
enum Hit {
    Pdf(MixedReferenceCitation),
    Word(WordCitation),
    Excel(ExcelCitation),
}

#[derive(Clone, PartialEq)]
pub(super) struct OfficeHit {
    source: usize,
    hit: Hit,
}

impl OfficeHit {
    pub(super) fn original_location(&self) -> Option<String> {
        let Hit::Excel(citation) = &self.hit else { return None };
        Some(format!("{}!{}", visible_text(citation.sheet()), citation.cell()))
    }

    pub(super) fn same_source(&self, other: &Self) -> bool {
        self.source == other.source
    }
}

pub(super) struct Sources {
    documents: Vec<(FolderRelativePath, Document)>,
    pdfs: Option<TemporaryReferences>,
}

impl Sources {
    pub(super) fn workbook_fingerprint(&self) -> Option<(LinkedFileIdentity, [u8; 32])> {
        let [(_, Document::Excel(reference))] = self.documents.as_slice() else { return None };
        reference.linked_fingerprint()
    }

    pub(super) fn search_stable_workbook(
        &mut self, store: &mut WorkspaceStore, query: &str, selected: &FolderRelativePath,
        expected: (LinkedFileIdentity, [u8; 32]),
        budget: Option<&mut u64>,
    ) -> Result<(SearchOutput, jueony_editor_native::workspaces::LinkedDocumentHold), TemporaryReferenceError> {
        let [(path, Document::Excel(reference))] = self.documents.as_mut_slice() else { return Err(stale()) };
        if &*path != selected { return Err(stale()); }
        let (hits, more, hold) = reference.find_linked_held(store, query, expected, budget)?;
        if reference.indexed_text_bytes() > MAX_OFFICE_TEXT_BYTES {
            return Err(TemporaryReferenceError::Index(ReferenceError::LimitReached));
        }
        let mut rows = Vec::new();
        let mut has_more = false;
        append_hits(&mut rows, &mut has_more, 0, path, hits.into_iter().map(Hit::Excel).collect(), more)?;
        Ok(((rows, has_more, 0), hold))
    }

    pub(super) fn search(
        &mut self, store: &mut WorkspaceStore, query: &str, folder: FolderId,
        extractor: Option<&PopplerPdfExtractor>, revision: u64,
    ) -> Result<(Vec<(String, SearchCitation)>, bool), TemporaryReferenceError> {
        self.search_checked(store, query, folder, extractor, revision, &|| Ok(()))
    }

    pub(super) fn search_checked(
        &mut self, store: &mut WorkspaceStore, query: &str, folder: FolderId,
        extractor: Option<&PopplerPdfExtractor>, revision: u64,
        check: &dyn Fn() -> Result<(), TemporaryReferenceError>,
    ) -> Result<(Vec<(String, SearchCitation)>, bool), TemporaryReferenceError> {
        let mut results = Vec::new();
        let mut has_more = false;
        for position in 0..self.documents.len() {
            check()?;
            let (_, document) = &self.documents[position];
            let (hits, more) = match self.find_document(store, document, query) {
                Ok(matches) => matches,
                Err(TemporaryReferenceError::SourceChanged) => {
                    if store.state().revision() != revision {
                        return Err(TemporaryReferenceError::WrongChat);
                    }
                    let (path, document) = &self.documents[position];
                    let replacement = match document {
                        Document::Pdf(id) => Document::Pdf(
                            self.pdfs.as_mut().ok_or_else(stale)?.refresh_linked_pdf(
                                store, *id, extractor.ok_or(TemporaryReferenceError::InvalidPath)?,
                            )?,
                        ),
                        Document::Word(_) => Document::Word(WordReference::attach_linked(store, folder, path)?),
                        Document::Excel(_) => Document::Excel(ExcelReference::attach_linked(store, folder, path)?),
                    };
                    let text_used: usize = self.documents.iter().enumerate().filter(|(index, _)| *index != position)
                        .map(|(_, (_, document))| document.text_bytes()).sum();
                    if replacement.text_bytes() > MAX_OFFICE_TEXT_BYTES - text_used {
                        return Err(TemporaryReferenceError::Index(ReferenceError::LimitReached));
                    }
                    if store.state().revision() != revision {
                        return Err(TemporaryReferenceError::WrongChat);
                    }
                    self.documents[position].1 = replacement;
                    self.find_document(store, &self.documents[position].1, query)?
                }
                Err(error) => return Err(error),
            };
            append_hits(&mut results, &mut has_more, position, &self.documents[position].0, hits, more)?;
        }
        Ok((results, has_more))
    }

    pub(super) fn attach(
        store: &mut WorkspaceStore, folder: FolderId, paths: Vec<FolderRelativePath>,
        extractor: Option<&PopplerPdfExtractor>, revision: u64,
    ) -> Result<Self, TemporaryReferenceError> {
        Self::attach_checked(store, folder, paths, extractor, revision, &|| Ok(()))
    }

    pub(super) fn attach_checked(
        store: &mut WorkspaceStore, folder: FolderId, mut paths: Vec<FolderRelativePath>,
        extractor: Option<&PopplerPdfExtractor>, revision: u64,
        check: &dyn Fn() -> Result<(), TemporaryReferenceError>,
    ) -> Result<Self, TemporaryReferenceError> {
        if paths.len() > MAX_SOURCES {
            return Err(TemporaryReferenceError::Index(ReferenceError::LimitReached));
        }
        let mut seen = std::collections::BTreeSet::new();
        if paths.iter().any(|path| !seen.insert(path.as_path())) {
            return Err(TemporaryReferenceError::Transfer(ReferenceTransferError::DuplicateCitation));
        }
        paths.sort_unstable_by(|left, right| left.as_path().cmp(right.as_path()));
        let mut documents = Vec::new();
        let mut pdfs = None;
        let mut remaining = MAX_OFFICE_TEXT_BYTES;
        for path in paths {
            check()?;
            let (document, bytes) = if is_pdf(path.as_path()) {
                let extractor = extractor.ok_or(TemporaryReferenceError::InvalidPath)?;
                if pdfs.is_none() {
                    pdfs = Some(TemporaryReferences::new(store)?);
                }
                let references = pdfs.as_mut().expect("PDF session initialized");
                (Document::Pdf(references.attach_linked_pdf(store, folder, &path, extractor)?), 0)
            } else if is_word(path.as_path()) {
                let reference = WordReference::attach_linked(store, folder, &path)?;
                let bytes = reference.indexed_text_bytes();
                (Document::Word(reference), bytes)
            } else if is_excel(path.as_path()) {
                let reference = ExcelReference::attach_linked(store, folder, &path)?;
                let bytes = reference.indexed_text_bytes();
                (Document::Excel(reference), bytes)
            } else {
                return Err(TemporaryReferenceError::InvalidPath);
            };
            remaining = remaining.checked_sub(bytes)
                .ok_or(TemporaryReferenceError::Index(ReferenceError::LimitReached))?;
            if store.state().revision() != revision {
                return Err(TemporaryReferenceError::WrongChat);
            }
            documents.push((path, document));
        }
        Ok(Self { documents, pdfs })
    }

    pub(super) fn hold_workbooks(
        &self, store: &mut WorkspaceStore, check: &dyn Fn() -> Result<(), TemporaryReferenceError>,
        holds: &mut Vec<jueony_editor_native::workspaces::LinkedDocumentHold>,
    ) -> Result<(), TemporaryReferenceError> {
        for (_, document) in &self.documents {
            check()?;
            let Document::Excel(reference) = document else { return Err(stale()) };
            holds.push(reference.hold_linked_for_publication(store)?);
        }
        Ok(())
    }

    #[cfg(test)]
    fn find(
        &self, store: &mut WorkspaceStore, query: &str,
    ) -> Result<(Vec<(String, SearchCitation)>, bool), TemporaryReferenceError> {
        let mut results = Vec::new();
        let mut has_more = false;
        for (source, (path, document)) in self.documents.iter().enumerate() {
            let (hits, more) = self.find_document(store, document, query)?;
            append_hits(&mut results, &mut has_more, source, path, hits, more)?;
        }
        Ok((results, has_more))
    }

    fn find_document(
        &self, store: &mut WorkspaceStore, document: &Document, query: &str,
    ) -> Result<(Vec<Hit>, bool), TemporaryReferenceError> {
        Ok(match document {
                Document::Pdf(id) => {
                    let matches = self.pdfs()?.find_mixed(store, &[*id], query)?;
                    (matches.citations.into_iter().map(Hit::Pdf).collect(), matches.has_more)
                }
                Document::Word(reference) => {
                    let (matches, more) = reference.find(store, query)?;
                    (matches.into_iter().map(Hit::Word).collect(), more)
                }
                Document::Excel(reference) => {
                    let (matches, more) = reference.find(store, query)?;
                    (matches.into_iter().map(Hit::Excel).collect(), more)
                }
        })
    }

    pub(super) fn preview(&self, store: &mut WorkspaceStore, hit: &OfficeHit) -> Result<String, TemporaryReferenceError> {
        let (_, document) = self.documents.get(hit.source).ok_or_else(stale)?;
        let excerpt = match (document, &hit.hit) {
            (Document::Pdf(id), Hit::Pdf(hit)) if *id == hit.reference() => self.pdfs()?.read_mixed(store, hit)?,
            (Document::Word(reference), Hit::Word(hit)) => reference.read_citation(store, hit)?,
            (Document::Excel(reference), Hit::Excel(hit)) => reference.read_citation(store, hit)?,
            _ => return Err(stale()),
        };
        Ok(excerpt.to_owned())
    }

    pub(super) fn bind_original(&self, store: &mut WorkspaceStore, hit: &OfficeHit) -> Result<OriginalBinding, String> {
        let Some((_, Document::Excel(reference))) = self.documents.get(hit.source) else {
            return Err(stale().to_string());
        };
        let Hit::Excel(citation) = &hit.hit else { return Err(stale().to_string()) };
        reference.bind_original(store, citation).map(OriginalBinding::Excel)
    }

    pub(super) fn selected(self, selection: OfficeHit) -> Result<SelectedReference, TemporaryReferenceError> {
        let (_, document) = self.documents.into_iter().nth(selection.source).ok_or_else(stale)?;
        match (document, selection.hit) {
            (Document::Pdf(id), Hit::Pdf(citation)) if id == citation.reference() => {
                let references = self.pdfs.ok_or_else(stale)?;
                Ok(SelectedReference::Pdf { references, citation })
            }
            (Document::Word(reference), Hit::Word(citation)) => Ok(SelectedReference::Word { reference, citation }),
            (Document::Excel(reference), Hit::Excel(citation)) => Ok(SelectedReference::Excel { reference, citation }),
            _ => Err(stale()),
        }
    }

    fn pdfs(&self) -> Result<&TemporaryReferences, TemporaryReferenceError> {
        self.pdfs.as_ref().ok_or_else(stale)
    }
}

impl Document {
    fn text_bytes(&self) -> usize {
        match self {
            Self::Pdf(_) => 0,
            Self::Word(reference) => reference.indexed_text_bytes(),
            Self::Excel(reference) => reference.indexed_text_bytes(),
        }
    }
}

fn append_hits(
    results: &mut Vec<(String, SearchCitation)>, has_more: &mut bool, source: usize,
    path: &FolderRelativePath, hits: Vec<Hit>, more: bool,
) -> Result<(), TemporaryReferenceError> {
    let remaining = MAX_MATCHES - results.len();
    *has_more |= more || hits.len() > remaining;
    for hit in hits.into_iter().take(remaining) {
        let location = match &hit {
            Hit::Pdf(hit) => format!("{}쪽", hit.pdf().ok_or_else(stale)?.page()),
            Hit::Word(hit) => format!("{}번째 문단", hit.paragraph()),
            Hit::Excel(hit) => format!("{}!{}", visible_text(hit.sheet()), hit.cell()),
        };
        let row = format!("{} · {}", display_path(path.as_path()), location);
        results.push((row, SearchCitation::Office(OfficeHit { source, hit })));
    }
    Ok(())
}

fn stale() -> TemporaryReferenceError {
    TemporaryReferenceError::Index(ReferenceError::StaleCitation)
}

pub(super) fn select_registered_pdf_ocr(
    owner: HWND, store: &mut WorkspaceStore, revision: u64, id: LinkedFileId,
) -> Result<Option<SelectedReference>, ReferenceSelectionDialogError> {
    use crate::pdf_ocr_copy_dialog::{self, ImportError};
    use ReferenceSelectionDialogError::{Ocr, Temporary, WrongFormat};
    let mut references = TemporaryReferences::new(store).map_err(Temporary)?;
    if store.state().revision() != revision { return Err(Temporary(TemporaryReferenceError::WrongChat)); }
    let capture = references.capture_registered_pdf_ocr(store, id).map_err(Temporary)?;
    let Some(input) = crate::story_dialog::edit_single_line(owner, "참고 PDF OCR 쪽과 언어",
        "쪽 번호와 설치된 OCR 언어를 입력하세요 (예: 1 ko).", "").map_err(|error| Ocr(error.to_string()))? else { return Ok(None) };
    let mut fields = input.split_whitespace();
    let (Some(page), Some(language), None) = (fields.next(), fields.next(), fields.next()) else {
        return Err(Ocr("쪽 번호와 설치된 OCR 언어를 입력하세요.".into()));
    };
    let Some(review) = pdf_ocr_copy_dialog::review_reference(owner, capture.path(), capture.bytes(), page, language)
        .map_err(|error| Ocr(match error {
            ImportError::Window(message) => message.into(),
            ImportError::Worker(message) => message,
        }))? else { return Ok(None) };
    let label = format!("[OCR {}] {}", review.language, display_path(Path::new(
        capture.path().file_name().unwrap_or_default())));
    let reference = references.attach_registered_pdf_ocr(store, capture, review).map_err(Temporary)?;
    let store = RefCell::new(store);
    let find = |query: &str, _| {
        let hits = references.find_mixed(&mut store.borrow_mut(), &[reference], query).map_err(|error| error.to_string())?;
        let rows = hits.citations.into_iter().map(|citation| {
            let at = citation.pdf().expect("registered PDF citation").page();
            (format!("{label} · {at}쪽"), SearchCitation::Office(OfficeHit { source: 0, hit: Hit::Pdf(citation) }))
        }).collect();
        Ok((rows, hits.has_more, 0))
    };
    let preview = |hit: &SearchCitation| match hit {
        SearchCitation::Office(OfficeHit { hit: Hit::Pdf(citation), .. }) =>
            references.read_mixed(&mut store.borrow_mut(), citation).map(str::to_owned).map_err(|error| error.to_string()),
        _ => Err(WrongFormat.to_string()),
    };
    match search_citation(owner, 1, false, false, Some(&find), &preview, None, None)? {
        Some(SearchCitation::Office(OfficeHit { hit: Hit::Pdf(citation), .. })) =>
            Ok(Some(SelectedReference::Pdf { references, citation })),
        Some(_) => Err(WrongFormat),
        None => Ok(None),
    }
}

pub(super) fn select_registered_excel(
    owner: HWND, store: &mut WorkspaceStore, workspace: WorkspaceId, revision: u64, id: LinkedFileId,
) -> Result<Option<SelectedReference>, ReferenceSelectionDialogError> {
    use ReferenceSelectionDialogError::{Temporary, WrongFormat};
    store.refresh().map_err(|_| Temporary(TemporaryReferenceError::SourceChanged))?;
    if store.state().active_workspace() != Some(workspace) || store.state().revision() != revision {
        return Err(Temporary(TemporaryReferenceError::SourceChanged));
    }
    let label = store.state().workspace(workspace).and_then(|scope| scope.linked_reference_files().iter()
        .find(|file| file.id() == id)).ok_or(WrongFormat)?.display_name().to_owned();
    let reference = ExcelReference::attach_registered(store, id).map_err(Temporary)?;
    if store.state().revision() != revision {
        return Err(Temporary(TemporaryReferenceError::SourceChanged));
    }
    let store = RefCell::new(store);
    let find = |query: &str, _| {
        let (hits, more) = reference.find(&mut store.borrow_mut(), query).map_err(|error| error.to_string())?;
        let rows = hits.into_iter().map(|citation| {
            let row = format!("{} · {}!{}", visible_text(&label), visible_text(citation.sheet()), citation.cell());
            (row, SearchCitation::Office(OfficeHit { source: 0, hit: Hit::Excel(citation) }))
        }).collect();
        Ok((rows, more, 0))
    };
    let preview = |hit: &SearchCitation| match hit {
        SearchCitation::Office(OfficeHit { source: 0, hit: Hit::Excel(citation) }) => reference
            .read_citation(&mut store.borrow_mut(), citation).map(str::to_owned).map_err(|error| error.to_string()),
        _ => Err(WrongFormat.to_string()),
    };
    let bind = |hit: &SearchCitation| match hit {
        SearchCitation::Office(OfficeHit { source: 0, hit: Hit::Excel(citation) }) => reference
            .bind_original(&mut store.borrow_mut(), citation).map(OriginalBinding::Excel),
        _ => Err(WrongFormat.to_string()),
    };
    let reopen = |binding: &OriginalBinding| match binding {
        OriginalBinding::Excel(binding) => binding.open(&mut store.borrow_mut()).map(str::to_owned),
        _ => Err(WrongFormat.to_string()),
    };
    let original = OriginalActions { bind: &bind, open: &reopen, pending_tab: None };
    match search_citation(owner, 1, false, false, Some(&find), &preview, Some(original), None)? {
        Some(SearchCitation::Office(OfficeHit { source: 0, hit: Hit::Excel(citation) })) =>
            Ok(Some(SelectedReference::Excel { reference, citation })),
        Some(_) => Err(WrongFormat),
        None => Ok(None),
    }
}

pub(super) fn select(
    owner: HWND, store: &mut WorkspaceStore, folder: FolderId, paths: Vec<FolderRelativePath>,
    extractor: Option<&PopplerPdfExtractor>, revision: u64,
) -> Result<Option<SelectedReference>, ReferenceSelectionDialogError> {
    use ReferenceSelectionDialogError::{Temporary, WrongFormat};
    let sources = Sources::attach(store, folder, paths, extractor, revision).map_err(Temporary)?;
    let count = sources.documents.len();
    let sources = RefCell::new(sources);
    let store = RefCell::new(store);
    let find = |query: &str, _| sources.borrow_mut().search(&mut store.borrow_mut(), query, folder, extractor, revision)
        .map(|(rows, more)| (rows, more, 0))
        .map_err(|error| error.to_string());
    let preview = |hit: &SearchCitation| match hit {
        SearchCitation::Office(hit) => sources.borrow().preview(&mut store.borrow_mut(), hit).map_err(|error| error.to_string()),
        _ => Err(WrongFormat.to_string()),
    };
    let bind = |hit: &SearchCitation| match hit {
        SearchCitation::Office(hit) => sources.borrow().bind_original(&mut store.borrow_mut(), hit),
        _ => Err(WrongFormat.to_string()),
    };
    let open = |binding: &OriginalBinding| match binding {
        OriginalBinding::Excel(binding) => binding.open(&mut store.borrow_mut()).map(str::to_owned),
        _ => Err(WrongFormat.to_string()),
    };
    let original = sources.borrow().documents.iter().any(|(_, doc)| matches!(doc, Document::Excel(_)))
        .then_some(OriginalActions { bind: &bind, open: &open, pending_tab: None });
    match search_citation(owner, count, false, false, Some(&find), &preview, original, None)? {
        Some(SearchCitation::Office(hit)) => sources.into_inner().selected(hit).map(Some).map_err(Temporary),
        Some(_) => Err(WrongFormat),
        None => Ok(None),
    }
}

#[cfg(test)]
#[path = "reference_office_selection_tests.rs"]
mod tests;
