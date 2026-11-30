//! N013: institution styles in a document that has never been saved.
//!
//! A saved document validates an import against its file's format. A new document
//! has no format yet, so the contract here is that the import must hold for both
//! save formats: a copy of the current revision is encoded as HWP and as HWPX,
//! reopened, and must accept the same reviewed package before the live document
//! takes it as one undoable edit.

use super::Host;
use crate::adapters::RhwpWrap;
use crate::contracts::{DocumentEngine, DocumentError, DocumentFormat};
use crate::model::DocumentVersion;

impl Host {
    #[cfg(windows)]
    pub(crate) fn import_reviewed_gallery_styles_before_first_save(
        &mut self, version: DocumentVersion, store: &mut crate::workspaces::WorkspaceStore,
        review: &crate::workspaces::StyleGalleryPreview, source: &std::path::Path,
    ) -> Result<(DocumentVersion, Vec<u8>), DocumentError> {
        use crate::workspaces::StyleGalleryPreviewError;
        if self.files.contains_key(&version.document) {
            // A bound document keeps the import validated against its own format.
            return Err(DocumentError::Unsupported);
        }
        self.current_document(version)?;
        store.with_reviewed_gallery_styles(review, source, |styles| {
            for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
                let engine = self.engine();
                let bytes = <RhwpWrap as DocumentEngine>::encode(
                    engine, self.current_document(version)?.engine_document(), format,
                )?;
                let mut copy = <RhwpWrap as DocumentEngine>::open(engine, &bytes)?;
                <RhwpWrap as DocumentEngine>::import_portable_styles(engine, &mut copy, styles, Some(format))?;
            }
            let document = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
            self.editing.import_portable_styles(document, version, styles, Some(DocumentFormat::Hwpx))
        }).map_err(|error| match error {
            StyleGalleryPreviewError::WorkspaceChanged | StyleGalleryPreviewError::SourceChanged => DocumentError::StaleVersion,
            _ => DocumentError::Unsupported,
        })?
    }
}
