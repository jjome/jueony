use std::ops::Range;

use super::*;
use crate::{
    model_runtime::ModelReferenceData, reference_transfer::MAX_EXCERPT_BYTES,
    workspaces::{FolderId, FolderRelativePath, LinkedDocumentHold, LinkedFileId, LinkedFileIdentity, LinkedFileSnapshot},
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

#[derive(Clone, Copy)]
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
    file: ExcelOriginalFile,
    text: String,
}

enum ExcelOriginalFile {
    Folder(LinkedFileSnapshot),
    Registered { profile: PathBuf, workspace: WorkspaceId, source: RegisteredWorkbook, fingerprint: [u8; 32] },
}

impl ExcelOriginal {
    pub fn open(&self, store: &mut WorkspaceStore) -> Result<&str, String> {
        match &self.file {
            ExcelOriginalFile::Folder(file) => { file.open(store).map_err(|error| error.to_string())?; }
            ExcelOriginalFile::Registered { profile, workspace, source, fingerprint } => {
                source.verified_bytes(store, profile, *workspace, *fingerprint).map_err(|error| error.to_string())?;
            }
        }
        Ok(&self.text)
    }
}

pub struct ExcelReferenceReview {
    model: ModelSelection,
    destination: String,
    workspace_revision: u64,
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
        self.find_indexed(scope, needle)
    }

    fn find_indexed(
        &self, scope: u64, needle: &str,
    ) -> Result<(Vec<ExcelCitation>, bool), TemporaryReferenceError> {
        if needle.trim().is_empty() {
            return Err(TemporaryReferenceError::Index(ReferenceError::InvalidQuery));
        }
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

    /// File identity and fingerprint captured by the current linked index.
    pub fn linked_fingerprint(&self) -> Option<(LinkedFileIdentity, [u8; 32])> {
        self.linked.as_ref().map(|(_, _, identity)| (*identity, self.source.fingerprint))
    }

    /// Reuse the current workbook index unless the stable, held input differs.
    pub fn find_linked_held(
        &mut self, store: &mut WorkspaceStore, needle: &str,
        expected: (LinkedFileIdentity, [u8; 32]), budget: Option<&mut u64>,
    ) -> Result<(Vec<ExcelCitation>, bool, LinkedDocumentHold), TemporaryReferenceError> {
        let scope = self.scope.checked_index(store)?.identity();
        let (folder, path, _) = self.linked.as_ref().ok_or(TemporaryReferenceError::SourceChanged)?;
        let (bytes, identity, hold) = store.read_linked_original_held_with_budget(self.scope.workspace, *folder, path, budget)
            .map_err(TemporaryReferenceError::LinkedRead)?;
        let observed: (LinkedFileIdentity, [u8; 32]) = (identity, Sha256::digest(&bytes).into());
        if observed != expected { return Err(TemporaryReferenceError::SourceChanged); }
        let scope = if self.source.fingerprint != observed.1 {
            let replacement = Self::from_source(TemporaryReferences::new(store)?, path.as_path(), &bytes,
                Some((*folder, path.clone(), identity)))?;
            *self = replacement;
            self.scope.checked_index(store)?.identity()
        } else if self.linked_fingerprint() != Some(observed) {
            self.scope = TemporaryReferences::new(store)?;
            self.linked = Some((*folder, path.clone(), identity));
            self.scope.checked_index(store)?.identity()
        } else { scope };
        let (hits, more) = self.find_indexed(scope, needle)?;
        Ok((hits, more, hold))
    }

    pub fn read_citation(
        &self, store: &mut WorkspaceStore, citation: &ExcelCitation,
    ) -> Result<&str, TemporaryReferenceError> {
        let scope = self.scope.checked_index(store)?.identity();
        let excerpt = self.excerpt(scope, citation)?;
        self.verified_bytes(store)?;
        Ok(excerpt)
    }

    /// The surrounding cell text stays local. Transfers still use the selected byte range.
    pub fn read_original_cell(
        &self, store: &mut WorkspaceStore, citation: &ExcelCitation,
    ) -> Result<&str, TemporaryReferenceError> {
        self.read_citation(store, citation)?;
        self.cell_text(citation)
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
        let (file, bytes) = if let Some(source) = self.registered {
            let bytes = self.verified_bytes(store).map_err(|error| error.to_string())?;
            (ExcelOriginalFile::Registered { profile: self.scope.profile.clone(), workspace: self.scope.workspace,
                source, fingerprint: self.source.fingerprint }, bytes)
        } else {
            let (folder, path, identity) = self.linked.as_ref().ok_or("연결된 XLSX 원본만 확인할 수 있습니다.")?;
            let (file, bytes) = LinkedFileSnapshot::bind(
                store, self.scope.workspace, store.state().revision(), *folder, path.clone(), self.source.fingerprint, Some(*identity),
            ).map_err(|error| error.to_string())?;
            (ExcelOriginalFile::Folder(file), bytes)
        };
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
            model: model.clone(), destination: model.destination(),
            workspace_revision: store.state().revision(), citation: citation.clone(),
            label: self.label.clone(), excerpt: excerpt.to_owned(),
        })
    }

    pub fn consume_approval(
        &self, store: &mut WorkspaceStore, model: &ModelSelection, approved: ApprovedExcelReference,
    ) -> Result<ModelReferenceData, TemporaryReferenceError> {
        self.scope.checked_index(store)?;
        let review = approved.0;
        if store.state().revision() != review.workspace_revision {
            return Err(TemporaryReferenceError::WrongChat);
        }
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
        self.scope.checked_index(store)?;
        if store.state().revision() != review.workspace_revision {
            return Err(TemporaryReferenceError::WrongChat);
        }
        Ok(ModelReferenceData::from_approved_excel(ValidatedExcelReference(review)))
    }

    fn excerpt(&self, scope: u64, citation: &ExcelCitation) -> Result<&str, TemporaryReferenceError> {
        let stale = || TemporaryReferenceError::Index(ReferenceError::StaleCitation);
        if citation.scope != scope {
            return Err(stale());
        }
        self.cell_text(citation)?.get(citation.bytes.clone()).ok_or_else(stale)
    }

    fn cell_text(&self, citation: &ExcelCitation) -> Result<&str, TemporaryReferenceError> {
        self.sheets.get(&citation.sheet).and_then(|sheet| sheet.get(&citation.cell)).map(String::as_str)
            .ok_or(TemporaryReferenceError::Index(ReferenceError::StaleCitation))
    }

    fn verified_bytes(&self, store: &mut WorkspaceStore) -> Result<Vec<u8>, TemporaryReferenceError> {
        if let Some(registered) = &self.registered {
            return registered.verified_bytes(store, &self.scope.profile, self.scope.workspace, self.source.fingerprint);
        }
        if self.linked.is_none() { return verified_source(&self.source); }
        self.verified_linked_bytes(store).map(|(bytes, _)| bytes)
    }

    /// Keep a verified linked workbook stable until its search results are published.
    pub fn hold_linked_for_publication(&self, store: &mut WorkspaceStore) -> Result<LinkedDocumentHold, TemporaryReferenceError> {
        self.scope.checked_index(store)?;
        self.verified_linked_bytes(store).map(|(_, hold)| hold)
    }

    /// Recheck a previously approved cell and keep its connected workbook
    /// open through application. Only the approved model write may advance the generation.
    pub fn hold_for_approved_edit(
        &self, store: &mut WorkspaceStore, citation: &ExcelCitation, approved_revision: u64,
    ) -> Result<LinkedDocumentHold, TemporaryReferenceError> {
        let scope = self.scope.checked_index(store)?.identity();
        self.excerpt(scope, citation)?;
        if let Some(registered) = self.registered {
            if registered.revision != approved_revision {
                return Err(TemporaryReferenceError::SourceChanged);
            }
            let (bytes, identity, hold) = store.read_reference_file_held(self.scope.workspace, registered.id)
                .map_err(|_| TemporaryReferenceError::SourceChanged)?;
            if identity != registered.identity {
                return Err(TemporaryReferenceError::SourceChanged);
            }
            check_fingerprint(&self.source, &bytes)?;
            return Ok(hold);
        }
        self.verified_linked_bytes(store).map(|(_, hold)| hold)
    }

    pub fn is_connected(&self) -> bool {
        self.linked.is_some() || self.registered.is_some()
    }

    fn verified_linked_bytes(&self, store: &WorkspaceStore) -> Result<(Vec<u8>, LinkedDocumentHold), TemporaryReferenceError> {
        let (folder, path, expected_identity) = self.linked.as_ref().ok_or(TemporaryReferenceError::SourceChanged)?;
        let (bytes, identity, hold) = store.read_linked_original_held_with_budget(self.scope.workspace, *folder, path, None)
            .map_err(TemporaryReferenceError::LinkedRead)?;
        if identity != *expected_identity {
            return Err(TemporaryReferenceError::SourceChanged);
        }
        check_fingerprint(&self.source, &bytes)?;
        Ok((bytes, hold))
    }
}

impl RegisteredWorkbook {
    fn verified_bytes(&self, store: &mut WorkspaceStore, profile: &Path, workspace: WorkspaceId, fingerprint: [u8; 32])
        -> Result<Vec<u8>, TemporaryReferenceError> {
        let changed = TemporaryReferenceError::SourceChanged;
        store.refresh().map_err(|_| TemporaryReferenceError::SourceChanged)?;
        if store.directory() != profile || store.state().revision() != self.revision {
            return Err(changed);
        }
        let (bytes, identity) = store.read_reference_file(workspace, self.id)
            .map_err(|_| TemporaryReferenceError::SourceChanged)?;
        if store.state().revision() != self.revision || identity != self.identity
            || <[u8; 32]>::from(Sha256::digest(&bytes)) != fingerprint
        {
            return Err(changed);
        }
        Ok(bytes)
    }
}
