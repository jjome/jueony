use std::ops::Range;

use super::*;
use crate::{
    model_runtime::ModelReferenceData, reference_transfer::MAX_EXCERPT_BYTES,
    workspaces::{FolderId, FolderRelativePath, LinkedFileId, LinkedFileIdentity, LinkedFileSnapshot},
};

#[path = "excel_workbook.rs"]
mod workbook;
use workbook::{Sheet, address_position, valid_address};

const MAX_MATCHES: usize = 64;

/// An explicitly selected workbook held in the active profile, workspace and chat.
pub struct ExcelReference {
    scope: TemporaryReferences,
    source: Source,
    linked: Option<(FolderId, FolderRelativePath, LinkedFileIdentity)>,
    registered: Option<RegisteredWorkbook>,
    label: String,
    sheets: BTreeMap<String, Sheet>,
}

struct RegisteredWorkbook {
    id: LinkedFileId,
    revision: u64,
    identity: LinkedFileIdentity,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ExcelCitation {
    scope: u64,
    sheet: String,
    cell: String,
    bytes: Range<usize>,
}

impl ExcelCitation {
    pub fn sheet(&self) -> &str { &self.sheet }
    pub fn cell(&self) -> &str { &self.cell }
    pub fn bytes(&self) -> Range<usize> { self.bytes.clone() }
}

/// A read-only view of one explicitly selected linked workbook cell.
pub struct ExcelOriginal {
    file: LinkedFileSnapshot,
    text: String,
}

impl ExcelOriginal {
    pub fn open(&self, store: &mut WorkspaceStore) -> Result<&str, String> {
        self.file.open(store).map_err(|error| error.to_string())?;
        Ok(&self.text)
    }
}

pub struct ExcelReferenceReview {
    model: ModelSelection,
    destination: String,
    citation: ExcelCitation,
    label: String,
    excerpt: String,
}

impl ExcelReferenceReview {
    pub fn model(&self) -> &ModelSelection { &self.model }
    pub fn destination(&self) -> &str { &self.destination }
    pub fn citation(&self) -> &ExcelCitation { &self.citation }
    pub fn label(&self) -> &str { &self.label }
    pub fn excerpt(&self) -> &str { &self.excerpt }

    /// Call only after explicit approval of the displayed cell and destination.
    pub fn approve(self) -> ApprovedExcelReference { ApprovedExcelReference(self) }
}

pub struct ApprovedExcelReference(ExcelReferenceReview);
pub(crate) struct ValidatedExcelReference(ExcelReferenceReview);

impl ValidatedExcelReference {
    pub(crate) fn into_parts(self) -> (ModelSelection, String, ExcelCitation, String, String) {
        let review = self.0;
        (review.model, review.destination, review.citation, review.label, review.excerpt)
    }
}

impl ExcelReference {
    pub fn indexed_text_bytes(&self) -> usize {
        self.sheets.values().flat_map(|sheet| sheet.values()).map(String::len).sum()
    }

    pub fn attach(store: &mut WorkspaceStore, path: &Path) -> Result<Self, TemporaryReferenceError> {
        let scope = TemporaryReferences::new(store)?;
        if !path.is_absolute() {
            return Err(TemporaryReferenceError::InvalidPath);
        }
        let bytes = read_source(path)?;
        Self::from_source(scope, path, &bytes, None)
    }

    pub fn attach_linked(
        store: &mut WorkspaceStore, folder: FolderId, path: &FolderRelativePath,
    ) -> Result<Self, TemporaryReferenceError> {
        let scope = TemporaryReferences::new(store)?;
        let (bytes, identity) = store.read_linked_original_snapshot(scope.workspace, folder, path)
            .map_err(TemporaryReferenceError::LinkedRead)?;
        Self::from_source(scope, path.as_path(), &bytes, Some((folder, path.clone(), identity)))
    }

    /// Index a single workbook explicitly connected to the active workspace.
    pub fn attach_registered(
        store: &mut WorkspaceStore, id: LinkedFileId,
    ) -> Result<Self, TemporaryReferenceError> {
        let scope = TemporaryReferences::new(store)?;
        let revision = store.state().revision();
        let file = store.state().workspace(scope.workspace)
            .and_then(|workspace| workspace.linked_reference_files().iter().find(|file| file.id() == id))
            .ok_or(TemporaryReferenceError::SourceChanged)?;
        let path = file.path().to_owned();
        let label = file.display_name().to_owned();
        if !path.extension().is_some_and(|extension| extension.eq_ignore_ascii_case("xlsx")) {
            return Err(TemporaryReferenceError::InvalidExcelDocument);
        }
        let (bytes, identity) = store.read_reference_file(scope.workspace, id)
            .map_err(|_| TemporaryReferenceError::SourceChanged)?;
        if store.state().revision() != revision {
            return Err(TemporaryReferenceError::SourceChanged);
        }
        let mut reference = Self::from_source(scope, &path, &bytes, None)?;
        reference.label = label;
        reference.registered = Some(RegisteredWorkbook { id, revision, identity });
        Ok(reference)
    }

    fn from_source(
        scope: TemporaryReferences, path: &Path, bytes: &[u8], linked: Option<(FolderId, FolderRelativePath, LinkedFileIdentity)>,
    ) -> Result<Self, TemporaryReferenceError> {
        let label = path.file_name().and_then(|name| name.to_str())
            .filter(|name| name.len() <= 512 && !name.chars().any(char::is_control))
            .ok_or(TemporaryReferenceError::InvalidPath)?.to_owned();
        if !path.extension().is_some_and(|extension| extension.eq_ignore_ascii_case("xlsx")) {
            return Err(TemporaryReferenceError::InvalidExcelDocument);
        }
        let sheets = workbook::extract(bytes)?;
        let source = Source { path: path.to_owned(), fingerprint: Sha256::digest(bytes).into() };
        Ok(Self { scope, source, linked, registered: None, label, sheets })
    }

    pub fn close(&mut self) {
        self.scope.close();
        self.sheets.clear();
    }

    pub fn sheet_names(&self, store: &mut WorkspaceStore) -> Result<Vec<&str>, TemporaryReferenceError> {
        self.scope.checked_index(store)?;
        self.verified_bytes(store)?;
        Ok(self.sheets.keys().map(String::as_str).collect())
    }

    /// Cite the extracted value of one explicitly chosen cell. Supported date serials use ISO text.
    /// Blank and unsupported cells yield no citation. The range addresses the extracted UTF-8 value.
    pub fn cite_cell(
        &self, store: &mut WorkspaceStore, sheet: &str, cell: &str,
    ) -> Result<Option<ExcelCitation>, TemporaryReferenceError> {
        let scope = self.scope.checked_index(store)?.identity();
        let cell = cell.to_ascii_uppercase();
        if !valid_address(&cell) {
            return Err(TemporaryReferenceError::InvalidExcelCell);
        }
        self.verified_bytes(store)?;
        let sheet_data = self.sheets.get(sheet).ok_or(TemporaryReferenceError::UnknownExcelSheet)?;
        Ok(sheet_data.get(&cell).map(|value| ExcelCitation {
            scope, sheet: sheet.to_owned(), cell, bytes: 0..value.len(),
        }))
    }

    pub fn find(
        &self, store: &mut WorkspaceStore, needle: &str,
    ) -> Result<(Vec<ExcelCitation>, bool), TemporaryReferenceError> {
        let scope = self.scope.checked_index(store)?.identity();
        if needle.trim().is_empty() {
            return Err(TemporaryReferenceError::Index(ReferenceError::InvalidQuery));
        }
        self.verified_bytes(store)?;
        let mut hits = Vec::new();
        for (sheet, cells) in &self.sheets {
            let mut matching: Vec<_> = cells.iter().filter(|(_, value)| value.contains(needle)).collect();
            matching.sort_unstable_by_key(|(cell, _)| address_position(cell));
            for (cell, value) in matching {
                for (start, excerpt) in value.match_indices(needle) {
                    if hits.len() == MAX_MATCHES {
                        return Ok((hits, true));
                    }
                    hits.push(ExcelCitation {
                        scope, sheet: sheet.clone(), cell: cell.clone(), bytes: start..start + excerpt.len(),
                    });
                }
            }
        }
        Ok((hits, false))
    }

    pub fn read_citation(
        &self, store: &mut WorkspaceStore, citation: &ExcelCitation,
    ) -> Result<&str, TemporaryReferenceError> {
        let scope = self.scope.checked_index(store)?.identity();
        let excerpt = self.excerpt(scope, citation)?;
        self.verified_bytes(store)?;
        Ok(excerpt)
    }

    pub fn load_citation(
        &self, store: &mut WorkspaceStore, citation: &ExcelCitation,
    ) -> Result<Vec<u8>, TemporaryReferenceError> {
        let scope = self.scope.checked_index(store)?.identity();
        self.excerpt(scope, citation)?;
        self.verified_bytes(store)
    }

    pub fn bind_original(
        &self, store: &mut WorkspaceStore, citation: &ExcelCitation,
    ) -> Result<ExcelOriginal, String> {
        let scope = self.scope.checked_index(store).map_err(|error| error.to_string())?.identity();
        self.excerpt(scope, citation).map_err(|error| error.to_string())?;
        let (folder, path, identity) = self.linked.as_ref().ok_or("연결된 XLSX 원본만 확인할 수 있습니다.")?;
        let revision = store.state().revision();
        let (file, bytes) = LinkedFileSnapshot::bind(
            store, self.scope.workspace, revision, *folder, path.clone(), self.source.fingerprint, Some(*identity),
        ).map_err(|error| error.to_string())?;
        workbook::check_original_package(&bytes)?;
        let text = self.sheets[&citation.sheet][&citation.cell].clone();
        Ok(ExcelOriginal { file, text })
    }

    pub fn capture_review(
        &self, store: &mut WorkspaceStore, model: &ModelSelection, citation: &ExcelCitation,
    ) -> Result<ExcelReferenceReview, TemporaryReferenceError> {
        let excerpt = self.read_citation(store, citation)?;
        if excerpt.len() > MAX_EXCERPT_BYTES {
            return Err(TemporaryReferenceError::Transfer(ReferenceTransferError::LimitReached));
        }
        Ok(ExcelReferenceReview {
            model: model.clone(), destination: model.destination(), citation: citation.clone(),
            label: self.label.clone(), excerpt: excerpt.to_owned(),
        })
    }

    pub fn consume_approval(
        &self, store: &mut WorkspaceStore, model: &ModelSelection, approved: ApprovedExcelReference,
    ) -> Result<ModelReferenceData, TemporaryReferenceError> {
        self.scope.checked_index(store)?;
        let review = approved.0;
        use ReferenceTransferError::*;
        if review.model != *model {
            return Err(TemporaryReferenceError::Transfer(ModelChanged));
        }
        if review.destination != model.destination() {
            return Err(TemporaryReferenceError::Transfer(DestinationChanged));
        }
        if self.read_citation(store, &review.citation)? != review.excerpt || self.label != review.label {
            return Err(TemporaryReferenceError::Transfer(ContentChanged));
        }
        Ok(ModelReferenceData::from_approved_excel(ValidatedExcelReference(review)))
    }

    fn excerpt(&self, scope: u64, citation: &ExcelCitation) -> Result<&str, TemporaryReferenceError> {
        let stale = || TemporaryReferenceError::Index(ReferenceError::StaleCitation);
        if citation.scope != scope {
            return Err(stale());
        }
        self.sheets.get(&citation.sheet).and_then(|sheet| sheet.get(&citation.cell))
            .and_then(|value| value.get(citation.bytes.clone())).ok_or_else(stale)
    }

    fn verified_bytes(&self, store: &mut WorkspaceStore) -> Result<Vec<u8>, TemporaryReferenceError> {
        if let Some(registered) = &self.registered {
            if store.state().revision() != registered.revision {
                return Err(TemporaryReferenceError::SourceChanged);
            }
            let (bytes, identity) = store.read_reference_file(self.scope.workspace, registered.id)
                .map_err(|_| TemporaryReferenceError::SourceChanged)?;
            if store.state().revision() != registered.revision || identity != registered.identity {
                return Err(TemporaryReferenceError::SourceChanged);
            }
            check_fingerprint(&self.source, &bytes)?;
            return Ok(bytes);
        }
        let Some((folder, path, expected_identity)) = &self.linked else { return verified_source(&self.source) };
        let (bytes, identity) = store.read_linked_original_snapshot(self.scope.workspace, *folder, path)
            .map_err(TemporaryReferenceError::LinkedRead)?;
        if identity != *expected_identity {
            return Err(TemporaryReferenceError::SourceChanged);
        }
        check_fingerprint(&self.source, &bytes)?;
        Ok(bytes)
    }
}
