use std::ops::Range;

use super::*;
use crate::{
    model_runtime::ModelReferenceData,
    reference_transfer::{MAX_CITATIONS, MAX_EXCERPT_BYTES, MAX_TEXT_BYTES},
};

pub struct PdfReferenceExcerpt {
    pub label: String,
    pub page: usize,
    pub bytes: Range<usize>,
    pub excerpt: String,
}

pub struct PdfReferenceReview {
    model: ModelSelection,
    destination: String,
    workspace_revision: u64,
    hits: Vec<MixedReferenceCitation>,
    entries: Vec<PdfReferenceExcerpt>,
}

impl PdfReferenceReview {
    pub fn model(&self) -> &ModelSelection {
        &self.model
    }

    pub fn destination(&self) -> &str {
        &self.destination
    }

    pub fn entries(&self) -> &[PdfReferenceExcerpt] {
        &self.entries
    }

    /// Call after the user explicitly approves these excerpts and this destination.
    pub fn approve(self) -> ApprovedPdfReferences {
        ApprovedPdfReferences(self)
    }
}

pub struct ApprovedPdfReferences(PdfReferenceReview);

pub(crate) struct ValidatedPdfReferences(PdfReferenceReview);

impl ValidatedPdfReferences {
    pub(crate) fn into_parts(self) -> (ModelSelection, String, Vec<PdfReferenceExcerpt>) {
        let review = self.0;
        (review.model, review.destination, review.entries)
    }
}

impl TemporaryReferences {
    pub fn capture_pdf_review(
        &self, store: &mut WorkspaceStore, model: &ModelSelection, selected: &[MixedReferenceCitation],
    ) -> Result<PdfReferenceReview, TemporaryReferenceError> {
        self.checked_index(store)?;
        let workspace_revision = store.state().revision();
        use ReferenceTransferError::*;
        if selected.is_empty() {
            return Err(TemporaryReferenceError::Transfer(EmptySelection));
        }
        if selected.len() > MAX_CITATIONS {
            return Err(TemporaryReferenceError::Transfer(LimitReached));
        }
        let mut remaining = MAX_TEXT_BYTES;
        let mut entries = Vec::with_capacity(selected.len());
        for (position, hit) in selected.iter().enumerate() {
            if selected[..position].contains(hit) {
                return Err(TemporaryReferenceError::Transfer(DuplicateCitation));
            }
            let citation = hit.pdf().ok_or(TemporaryReferenceError::Transfer(UnavailableCitation))?;
            let excerpt = self.read_mixed(store, hit)?;
            let label = self.pdf_label(hit.reference())?;
            let bytes = label.len() + excerpt.len();
            if excerpt.len() > MAX_EXCERPT_BYTES || bytes > remaining {
                return Err(TemporaryReferenceError::Transfer(LimitReached));
            }
            remaining -= bytes;
            entries.push(PdfReferenceExcerpt {
                label: label.to_owned(),
                page: citation.page(),
                bytes: citation.bytes(),
                excerpt: excerpt.to_owned(),
            });
        }
        self.checked_approval_index(store, workspace_revision)?;
        Ok(PdfReferenceReview {
            model: model.clone(), destination: model.destination(), workspace_revision,
            hits: selected.to_vec(), entries,
        })
    }

    pub fn consume_pdf_approval(
        &self, store: &mut WorkspaceStore, model: &ModelSelection, approved: ApprovedPdfReferences,
    ) -> Result<ModelReferenceData, TemporaryReferenceError> {
        let review = approved.0;
        self.checked_approval_index(store, review.workspace_revision)?;
        use ReferenceTransferError::*;
        if review.model != *model {
            return Err(TemporaryReferenceError::Transfer(ModelChanged));
        }
        if review.destination != model.destination() {
            return Err(TemporaryReferenceError::Transfer(DestinationChanged));
        }
        for (hit, entry) in review.hits.iter().zip(&review.entries) {
            let current = self.read_mixed(store, hit)?;
            if current != entry.excerpt || self.pdf_label(hit.reference())? != entry.label {
                return Err(TemporaryReferenceError::Transfer(ContentChanged));
            }
        }
        self.checked_approval_index(store, review.workspace_revision)?;
        Ok(ModelReferenceData::from_approved_pdf(ValidatedPdfReferences(review)))
    }
}
